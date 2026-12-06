// Engine module: non-UI logic for the file converter
// No UI toolkit types in here; the Slint layer drives this through its public methods

use crate::converter::{
    build_output_path, convert_file, file_category, is_supported_output, Preset,
};
use crate::ffmpeg::{find_ffmpeg, find_ffprobe};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread;

// Shared format definitions: (extension, label, category)
pub(crate) const ALL_FORMATS: &[(&str, &str, &str)] = &[
    ("png", "Image → PNG", "image"),
    ("jpg", "Image → JPG", "image"),
    ("webp", "Image → WEBP", "image"),
    ("bmp", "Image → BMP", "image"),
    ("gif", "Image → GIF", "image"),
    ("tiff", "Image → TIFF", "image"),
    // HEIC is not offered: ffmpeg has no HEIF muxer/encoder, so it can only fail.
    ("avif", "Image → AVIF", "image"),
    ("mp4", "Video → MP4", "video"),
    ("mkv", "Video → MKV", "video"),
    ("webm", "Video → WEBM", "video"),
    ("avi", "Video → AVI", "video"),
    ("mov", "Video → MOV", "video"),
    ("mp3", "Audio → MP3", "audio"),
    ("m4a", "Audio → M4A", "audio"),
    ("aac", "Audio → AAC", "audio"),
    ("opus", "Audio → Opus", "audio"),
    ("wav", "Audio → WAV", "audio"),
    ("flac", "Audio → FLAC", "audio"),
    ("ogg", "Audio → OGG", "audio"),
];

/// Dropdown label shown for a format extension.
pub fn option_label(ext: &str) -> String {
    ALL_FORMATS
        .iter()
        .find(|(e, _, _)| *e == ext)
        .map(|(_, label, _)| (*label).to_string())
        .unwrap_or_else(|| ext.to_uppercase())
}

/// Reverse lookup: dropdown label back to its extension.
pub fn ext_for_label(label: &str) -> Option<&'static str> {
    ALL_FORMATS
        .iter()
        .find(|(_, l, _)| *l == label)
        .map(|(ext, _, _)| *ext)
}

pub fn preset_name(preset: Preset) -> &'static str {
    match preset {
        Preset::Small => "Small",
        Preset::Medium => "Medium",
        Preset::High => "High",
        Preset::Max => "Max",
        Preset::Custom => "Custom",
    }
}

pub fn preset_from_name(name: &str) -> Preset {
    match name {
        "Small" => Preset::Small,
        "High" => Preset::High,
        "Max" => Preset::Max,
        "Custom" => Preset::Custom,
        _ => Preset::Medium,
    }
}

/// User settings persisted to disk.
#[derive(serde::Serialize, serde::Deserialize, Default, Clone)]
pub struct Settings {
    #[serde(default)]
    pub last_output_dir: Option<String>,
    #[serde(default)]
    pub last_target_format: String,
    #[serde(default)]
    pub last_preset: String,
    #[serde(default = "default_true")]
    pub show_images: bool,
    #[serde(default = "default_true")]
    pub show_videos: bool,
    #[serde(default = "default_true")]
    pub show_audio: bool,
    #[serde(default)]
    pub skip_existing: bool,
    #[serde(default)]
    pub strip_metadata: bool,
    #[serde(default)]
    pub two_pass: bool,
    #[serde(default)]
    pub use_hw: bool,
    #[serde(default)]
    pub hw_accel: String,
    #[serde(default = "default_custom_quality")]
    pub last_custom_quality: u8,
    #[serde(default = "default_name_pattern")]
    pub output_name_pattern: String,
    #[serde(default = "default_theme")]
    pub theme: String,
}

fn default_name_pattern() -> String {
    "{name}".to_string()
}

fn default_theme() -> String {
    crate::themes::DEFAULT_THEME.to_string()
}

fn default_true() -> bool {
    true
}

fn default_custom_quality() -> u8 {
    50
}

impl Settings {
    pub fn load() -> Self {
        if let Some(config_dir) = dirs::config_dir() {
            let settings_file = config_dir.join("FileConverter").join("settings.json");
            if let Some(settings) = Self::load_from(&settings_file) {
                return settings;
            }
        }
        Settings {
            show_images: true,
            show_videos: true,
            show_audio: true,
            last_custom_quality: 50,
            skip_existing: true,
            theme: default_theme(),
            ..Default::default()
        }
    }

    fn load_from(path: &Path) -> Option<Self> {
        let data = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&data).ok()
    }

    pub fn save(&self) {
        if let Some(config_dir) = dirs::config_dir() {
            self.save_to(&config_dir.join("FileConverter").join("settings.json"));
        }
    }

    fn save_to(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(data) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, data);
        }
    }
}

/// One job in the conversion queue.
#[derive(Debug, Clone)]
struct FileEntry {
    /// Index into `input_paths`, used to report progress back to the UI.
    input_index: usize,
    input_path: String,
    output_path: String,
}

/// Messages sent from the conversion thread back to the UI thread.
#[derive(Debug, Clone)]
pub enum EngineMsg {
    Progress { file_index: usize, progress: f64 },
    FileFinished { file_index: usize, result: Result<(), String> },
}

pub struct ConversionEngine {
    pub input_paths: Vec<String>,
    pub output_dir: String,
    pub output_name_pattern: String,
    pub theme: String,
    pub target_format: String,
    pub preset: Preset,
    pub file_targets: HashMap<String, String>,
    pub show_images: bool,
    pub show_videos: bool,
    pub show_audio: bool,
    pub skip_existing: bool,
    pub strip_metadata: bool,
    pub two_pass: bool,
    pub use_hw: bool,
    pub hw_accel: String,
    pub custom_quality: u8,
    pub is_converting: bool,
    pub cancelling: bool,
    pub overwrite_pending: bool,
    pub batch_index: usize,
    pub batch_total: usize,
    /// Per input file progress, 0.0 - 1.0.
    pub file_progress: Vec<f64>,
    /// Per input file status: "Waiting", "Converting", "done", "failed".
    pub file_status: Vec<String>,
    pub log_lines: Vec<String>,
    /// Overall batch progress, 0.0 - 100.0.
    pub overall_progress: f64,
    pub status_text: String,
    /// Set when state changed outside of `handle_messages` (e.g. a file drop).
    pub ui_dirty: bool,
    pub ffmpeg_path: Option<String>,
    pub ffprobe_path: Option<String>,
    ffmpeg_checked: bool,
    batch_queue: Vec<FileEntry>,
    cancel_flag: Option<Arc<AtomicBool>>,
    tx: Option<mpsc::Sender<EngineMsg>>,
    rx: Option<mpsc::Receiver<EngineMsg>>,
    settings: Settings,
    settings_dirty: bool,
}

impl ConversionEngine {
    pub fn new() -> Self {
        let settings = Settings::load();
        let preset = preset_from_name(&settings.last_preset);
        let target_format = if settings.last_target_format.is_empty() {
            "png".to_string()
        } else {
            settings.last_target_format.clone()
        };
        let show_images = settings.show_images;
        let show_videos = settings.show_videos;
        let show_audio = settings.show_audio;
        let custom_quality = settings.last_custom_quality;
        let skip_existing = settings.skip_existing;
        let strip_metadata = settings.strip_metadata;
        let two_pass = settings.two_pass;
        let use_hw = settings.use_hw;
        let hw_accel = if settings.hw_accel.is_empty() {
            "auto".to_string()
        } else {
            settings.hw_accel.clone()
        };
        let output_dir = settings.last_output_dir.clone().unwrap_or_default();
        let output_name_pattern = if settings.output_name_pattern.trim().is_empty() {
            "{name}".to_string()
        } else {
            settings.output_name_pattern.clone()
        };
        let theme = crate::themes::normalize_theme(&settings.theme).to_string();

        Self {
            input_paths: vec![],
            output_dir,
            output_name_pattern,
            theme,
            target_format,
            preset,
            file_targets: HashMap::new(),
            show_images,
            show_videos,
            show_audio,
            skip_existing,
            strip_metadata,
            two_pass,
            use_hw,
            hw_accel,
            custom_quality,
            is_converting: false,
            cancelling: false,
            overwrite_pending: false,
            batch_index: 0,
            batch_total: 0,
            file_progress: vec![],
            file_status: vec![],
            log_lines: vec![],
            overall_progress: 0.0,
            status_text: "Ready".to_string(),
            ui_dirty: false,
            ffmpeg_path: None,
            ffprobe_path: None,
            ffmpeg_checked: false,
            batch_queue: Vec::new(),
            cancel_flag: None,
            tx: None,
            rx: None,
            settings,
            settings_dirty: false,
        }
    }

    pub fn take_receiver(&mut self) -> Option<mpsc::Receiver<EngineMsg>> {
        self.rx.take()
    }

    pub fn replace_receiver(&mut self, rx: mpsc::Receiver<EngineMsg>) {
        self.rx = Some(rx);
    }

    pub fn mark_dirty(&mut self) {
        self.settings_dirty = true;
    }

    fn save_settings_if_dirty(&mut self) {
        if !self.settings_dirty {
            return;
        }
        self.settings_dirty = false;
        self.settings.last_output_dir = if self.output_dir.is_empty() {
            None
        } else {
            Some(self.output_dir.clone())
        };
        self.settings.last_target_format = self.target_format.clone();
        self.settings.last_preset = preset_name(self.preset).to_string();
        self.settings.show_images = self.show_images;
        self.settings.show_videos = self.show_videos;
        self.settings.show_audio = self.show_audio;
        self.settings.skip_existing = self.skip_existing;
        self.settings.strip_metadata = self.strip_metadata;
        self.settings.two_pass = self.two_pass;
        self.settings.use_hw = self.use_hw;
        self.settings.hw_accel = self.hw_accel.clone();
        self.settings.last_custom_quality = self.custom_quality;
        self.settings.output_name_pattern = self.output_name_pattern.clone();
        self.settings.theme = self.theme.clone();
        self.settings.save();
    }

    pub fn check_ffmpeg(&mut self) {
        if self.ffmpeg_checked {
            return;
        }
        self.ffmpeg_checked = true;
        self.ffmpeg_path = find_ffmpeg();
        self.ffprobe_path = find_ffprobe();

        if self.ffmpeg_path.is_none() {
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    let cand = dir.join("ffmpeg.exe");
                    if cand.exists() {
                        self.ffmpeg_path = Some(cand.to_string_lossy().to_string());
                    }
                }
            }
        }
        if self.ffprobe_path.is_none() {
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    let cand = dir.join("ffprobe.exe");
                    if cand.exists() {
                        self.ffprobe_path = Some(cand.to_string_lossy().to_string());
                    }
                }
            }
        }

        if self.is_ffmpeg_ready() {
            self.log("ffmpeg and ffprobe found");
        } else {
            self.log("WARNING: ffmpeg or ffprobe not found");
        }
    }

    pub fn is_ffmpeg_ready(&self) -> bool {
        self.ffmpeg_path.is_some() && self.ffprobe_path.is_some()
    }

    fn suggest_output(&mut self) {
        if self.input_paths.is_empty() || !self.output_dir.is_empty() {
            return;
        }
        if let Some(parent) = Path::new(&self.input_paths[0]).parent() {
            self.output_dir = parent.to_string_lossy().to_string();
        }
        self.mark_dirty();
    }

    pub fn filtered_formats(&self) -> Vec<(&'static str, &'static str)> {
        ALL_FORMATS
            .iter()
            .filter(|(_, _, category)| match *category {
                "image" => self.show_images,
                "video" => self.show_videos,
                "audio" => self.show_audio,
                _ => true,
            })
            .map(|(ext, label, _)| (*ext, *label))
            .collect()
    }

    fn filtered_formats_for_category(&self, input_category: &str) -> Vec<(&'static str, &'static str)> {
        ALL_FORMATS
            .iter()
            .filter(|(_, _, cat)| *cat == input_category)
            .map(|(ext, label, _)| (*ext, *label))
            .collect()
    }

    /// Pick a sensible default target format for a newly added file.
    fn auto_format_for_file(&self, path: &str) -> String {
        let mut available = self.filtered_formats_for_category(file_category(path));
        if available.is_empty() {
            available = self.filtered_formats();
        }
        match available.first() {
            Some((ext, _)) => (*ext).to_string(),
            None => self.target_format.clone(),
        }
    }

    pub fn add_file(&mut self, path: String) {
        if self.is_converting {
            self.log("Cannot add files while converting");
            return;
        }
        // Any change to the queue invalidates a pending overwrite confirmation, otherwise
        // a file added after the prompt could be replaced without a second click.
        self.overwrite_pending = false;
        if self.input_paths.contains(&path) {
            self.log(&format!("Already in the list: {}", file_name_lossy(&path)));
            return;
        }
        if file_category(&path) == "unknown" {
            self.log(&format!("Unsupported file: {}", file_name_lossy(&path)));
            return;
        }
        let target = self.auto_format_for_file(&path);
        self.input_paths.push(path.clone());
        self.file_targets.insert(path.clone(), target);
        self.file_progress.push(0.0);
        self.file_status.push("Waiting".to_string());
        self.suggest_output();
        self.log(&format!("Added: {}", file_name_lossy(&path)));
        self.mark_dirty();
    }

    pub fn remove_file(&mut self, index: usize) {
        if self.is_converting {
            self.log("Cannot remove files while converting");
            return;
        }
        self.overwrite_pending = false;
        if index >= self.input_paths.len() {
            return;
        }
        let path = self.input_paths.remove(index);
        self.file_targets.remove(&path);
        self.file_progress.remove(index);
        self.file_status.remove(index);
        self.log(&format!("Removed: {}", file_name_lossy(&path)));
        self.mark_dirty();
    }

    pub fn clear_files(&mut self) {
        if self.is_converting {
            self.log("Cannot clear the queue while converting");
            return;
        }
        self.overwrite_pending = false;
        self.input_paths.clear();
        self.file_targets.clear();
        self.file_progress.clear();
        self.file_status.clear();
        self.overall_progress = 0.0;
        self.status_text = "Ready".to_string();
        self.mark_dirty();
    }

    pub fn add_folder(&mut self, dir: &str) {
        if self.is_converting {
            self.log("Cannot add files while converting");
            return;
        }
        let entries = match std::fs::read_dir(dir) {
            Ok(e) => e,
            Err(_) => {
                self.log("Could not read folder");
                return;
            }
        };
        let mut files: Vec<String> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let path_str = path.to_string_lossy().to_string();
            if file_category(&path_str) == "unknown" {
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            if is_supported_output(&ext) {
                files.push(path_str);
            }
        }
        if files.is_empty() {
            self.log("No supported media files found in folder");
            return;
        }
        for f in &files {
            self.add_file(f.clone());
        }
        self.log(&format!("Added {} file(s) from folder", files.len()));
    }

    pub fn set_file_format(&mut self, input_path: &str, format: String) {
        self.file_targets.insert(input_path.to_string(), format);
        // The overwrite confirmation belongs to one batch only.
        self.overwrite_pending = false;
        self.mark_dirty();
    }

    /// The dropdown reports labels, so resolve them back to extensions here.
    pub fn set_file_format_by_label(&mut self, index: usize, label: &str) {
        let Some(path) = self.input_paths.get(index).cloned() else {
            return;
        };
        let format = ext_for_label(label)
            .map(|e| e.to_string())
            .unwrap_or_else(|| self.target_format.clone());
        self.set_file_format(&path, format);
    }

    pub fn get_formats_for_file(&self, index: usize) -> Vec<(&'static str, &'static str)> {
        if index >= self.input_paths.len() {
            return vec![];
        }
        let path = &self.input_paths[index];
        self.filtered_formats_for_category(file_category(path))
    }

    pub fn get_file_format(&self, index: usize) -> String {
        if index >= self.input_paths.len() {
            return self.target_format.clone();
        }
        let path = &self.input_paths[index];
        self.file_targets
            .get(path)
            .cloned()
            .unwrap_or_else(|| self.target_format.clone())
    }

    pub fn convert_button_text(&self) -> String {
        if self.is_converting {
            "Converting...".to_string()
        } else if self.overwrite_pending {
            "Click Again to Overwrite".to_string()
        } else if self.input_paths.len() > 1 {
            format!("Convert All ({} files)", self.input_paths.len())
        } else {
            "Convert File".to_string()
        }
    }

    /// Files of the current batch that did not finish successfully (failed, waiting, or
    /// never started). Only this batch's entries count: file_status also holds the
    /// results of earlier runs, which used to inflate the summary.
    fn batch_failed_count(&self) -> usize {
        self.batch_queue
            .iter()
            .filter(|e| {
                self.file_status
                    .get(e.input_index)
                    .map(|s| s != "done")
                    .unwrap_or(true)
            })
            .count()
    }

    fn recompute_overall(&mut self) {
        if self.batch_total == 0 {
            self.overall_progress = 0.0;
            return;
        }
        // batch_index counts queue entries, which can be fewer than input files when
        // existing outputs were skipped, so look the progress up by input index.
        let input_index = self
            .batch_queue
            .get(self.batch_index)
            .map(|e| e.input_index)
            .unwrap_or(0);
        let current = self.file_progress.get(input_index).copied().unwrap_or(0.0);
        let done = self.batch_index as f64 + current;
        self.overall_progress = (done / self.batch_total as f64 * 100.0).clamp(0.0, 100.0);
    }

    /// Start the batch conversion.
    pub fn start_conversion(&mut self) {
        if self.is_converting {
            return;
        }
        if self.input_paths.is_empty() {
            self.log("Please select at least one input file");
            return;
        }
        if self.output_dir.is_empty() {
            self.log("Please choose an output folder first");
            return;
        }
        if !self.is_ffmpeg_ready() {
            self.log("ffmpeg/ffprobe not found - cannot convert");
            return;
        }

        let mut queue: Vec<FileEntry> = Vec::new();
        // Seed the used paths with every input so no output can replace another source file
        // in the same batch (e.g. a.jpg -> a.png while a.png is also queued).
        let mut taken: Vec<String> = self.input_paths.clone();
        for (input_index, input) in self.input_paths.iter().enumerate() {
            let target = self
                .file_targets
                .get(input)
                .cloned()
                .unwrap_or_else(|| self.target_format.clone());
            let output_path = build_output_path(
                &self.output_dir,
                &self.output_name_pattern,
                input,
                &target,
                &taken,
            );
            taken.push(output_path.clone());
            queue.push(FileEntry {
                input_index,
                input_path: input.clone(),
                output_path,
            });
        }

        // A confirmation only covers the click that follows it; starting a new batch must
        // ask again rather than overwrite silently.
        let overwrite_confirmed = std::mem::take(&mut self.overwrite_pending);

        if self.skip_existing && !overwrite_confirmed {
            // "Skip existing" means exactly that: drop those jobs instead of prompting.
            let before = queue.len();
            queue.retain(|e| !Path::new(&e.output_path).exists());
            let skipped = before - queue.len();
            if skipped > 0 {
                self.log(&format!(
                    "Skipped {} file(s) whose output already exists",
                    skipped
                ));
            }
            if queue.is_empty() {
                self.log("Nothing to convert (output files already exist)");
                return;
            }
        } else if !overwrite_confirmed {
            let existing = queue
                .iter()
                .filter(|e| Path::new(&e.output_path).exists())
                .count();
            if existing > 0 {
                self.overwrite_pending = true;
                self.log(&format!(
                    "{} output file(s) already exist. Click convert again to overwrite.",
                    existing
                ));
                return;
            }
        }

        for p in self.file_progress.iter_mut() {
            *p = 0.0;
        }
        for s in self.file_status.iter_mut() {
            *s = "Waiting".to_string();
        }
        self.batch_queue = queue;
        self.batch_index = 0;
        self.batch_total = self.batch_queue.len();
        self.cancel_flag = Some(Arc::new(AtomicBool::new(false)));
        self.cancelling = false;
        self.is_converting = true;
        self.overall_progress = 0.0;
        self.status_text = format!("File 1 of {}", self.batch_total);

        let (tx, rx) = mpsc::channel();
        self.tx = Some(tx);
        self.rx = Some(rx);

        self.start_next_batch_file();
    }

    fn start_next_batch_file(&mut self) {
        if self.batch_index >= self.batch_queue.len() {
            let failed = self.batch_failed_count();
            let total = self.batch_total;
            self.finish_batch(total - failed, failed);
            return;
        }

        let entry = self.batch_queue[self.batch_index].clone();
        let Some(ffmpeg) = self.ffmpeg_path.clone() else {
            self.log("ffmpeg not found - cannot convert");
            self.finish_batch(0, self.batch_total);
            return;
        };
        let Some(ffprobe) = self.ffprobe_path.clone() else {
            self.log("ffprobe not found - cannot convert");
            self.finish_batch(0, self.batch_total);
            return;
        };
        let preset = self.preset;
        let custom_quality = self.custom_quality;
        let strip_metadata = self.strip_metadata;
        let two_pass = self.two_pass;
        let use_hw = self.use_hw;
        let hw_accel = self.hw_accel.clone();
        let cancel_flag = match &self.cancel_flag {
            Some(flag) => flag.clone(),
            None => {
                self.log("Internal error: no cancel flag");
                self.finish_batch(0, self.batch_total);
                return;
            }
        };
        let tx = match &self.tx {
            Some(tx) => tx.clone(),
            None => {
                self.log("Internal error: no message channel");
                self.finish_batch(0, self.batch_total);
                return;
            }
        };

        let file_index = entry.input_index;
        if let Some(status) = self.file_status.get_mut(file_index) {
            *status = "Converting".to_string();
        }
        self.status_text = format!(
            "File {} of {}: {}",
            self.batch_index + 1,
            self.batch_total,
            file_name_lossy(&entry.input_path)
        );
        self.recompute_overall();
        self.log(&format!(
            "Starting: {} → {}",
            file_name_lossy(&entry.input_path),
            file_name_lossy(&entry.output_path)
        ));

        thread::spawn(move || {
            let mut last_progress = -1.0_f64;
            let result = convert_file(
                &ffmpeg,
                &ffprobe,
                &entry.input_path,
                &entry.output_path,
                preset,
                custom_quality,
                strip_metadata,
                two_pass,
                use_hw,
                &hw_accel,
                &cancel_flag,
                &mut |pct, _line| {
                    if cancel_flag.load(Ordering::Relaxed) {
                        return;
                    }
                    if (pct - last_progress).abs() >= 0.5 {
                        last_progress = pct;
                        let _ = tx.send(EngineMsg::Progress {
                            file_index,
                            progress: pct,
                        });
                    }
                },
            );

            let result = if cancel_flag.load(Ordering::Relaxed) {
                Err("Cancelled".to_string())
            } else {
                result
            };
            let _ = tx.send(EngineMsg::FileFinished { file_index, result });
        });
    }

    fn finish_batch(&mut self, succeeded: usize, failed: usize) {
        let was_cancelled = self.cancelling;
        self.is_converting = false;
        self.cancelling = false;
        self.cancel_flag = None;
        self.batch_queue.clear();
        self.batch_index = 0;
        self.batch_total = 0;
        self.status_text = if was_cancelled {
            "Cancelled".to_string()
        } else {
            "Ready".to_string()
        };
        if failed == 0 && succeeded > 0 {
            self.overall_progress = 100.0;
        }
        if was_cancelled {
            self.log("Conversion cancelled");
        } else {
            self.log(&format!(
                "Batch complete: {} succeeded, {} failed",
                succeeded, failed
            ));
        }
        self.mark_dirty();
    }

    pub fn cancel_conversion(&mut self) {
        if !self.is_converting {
            return;
        }
        if let Some(flag) = &self.cancel_flag {
            flag.store(true, Ordering::Relaxed);
        }
        self.cancelling = true;
        self.status_text = "Cancelling...".to_string();
        self.log("Cancellation requested");
    }

    /// Drain pending worker messages. Returns true when something changed.
    pub fn handle_messages(&mut self) -> bool {
        let Some(rx) = self.take_receiver() else {
            return false;
        };
        let mut changed = false;
        let mut finished = false;

        loop {
            match rx.try_recv() {
                Ok(EngineMsg::Progress {
                    file_index,
                    progress,
                }) => {
                    changed = true;
                    if let Some(p) = self.file_progress.get_mut(file_index) {
                        *p = (progress / 100.0).clamp(0.0, 1.0);
                    }
                    self.recompute_overall();
                }
                Ok(EngineMsg::FileFinished { file_index, result }) => {
                    changed = true;
                    let name = self
                        .input_paths
                        .get(file_index)
                        .map(|p| file_name_lossy(p))
                        .unwrap_or_default();
                    match result {
                        Ok(()) => {
                            if let Some(p) = self.file_progress.get_mut(file_index) {
                                *p = 1.0;
                            }
                            if let Some(s) = self.file_status.get_mut(file_index) {
                                *s = "done".to_string();
                            }
                            self.log(&format!("Finished: {}", name));
                        }
                        Err(err) => {
                            if let Some(s) = self.file_status.get_mut(file_index) {
                                *s = "failed".to_string();
                            }
                            self.log(&format!("Failed: {} ({})", name, err));
                        }
                    }

                    if self.cancelling {
                        let failed = self.batch_failed_count();
                        let total = self.batch_total;
                        self.finish_batch(total - failed, failed);
                        finished = true;
                        break;
                    }

                    self.batch_index += 1;
                    self.start_next_batch_file();
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    // The worker vanished without reporting (panic or killed process);
                    // never leave the UI stuck on "Converting..." forever.
                    if self.is_converting {
                        self.log("Conversion stopped unexpectedly");
                        let failed = self.batch_failed_count();
                        let total = self.batch_total;
                        self.finish_batch(total - failed, failed);
                        changed = true;
                    }
                    finished = true;
                    break;
                }
            }
        }

        if !finished {
            self.replace_receiver(rx);
        } else {
            self.save_settings_if_dirty();
        }

        changed
    }

    pub fn set_output_dir(&mut self, dir: String) {
        self.output_dir = dir;
        // A pending overwrite confirmation must not survive a change of destination.
        self.overwrite_pending = false;
        self.mark_dirty();
    }

    pub fn set_output_name_pattern(&mut self, pattern: String) {
        self.output_name_pattern = if pattern.is_empty() {
            "{name}".to_string()
        } else {
            pattern
        };
        self.overwrite_pending = false;
        self.mark_dirty();
    }

    /// Selects a palette by name. Unknown names (for example from a settings
    /// file written by a newer build) fall back to the default theme.
    pub fn set_theme(&mut self, name: &str) {
        let normalized = crate::themes::normalize_theme(name);
        if self.theme != normalized {
            self.theme = normalized.to_string();
            self.mark_dirty();
            // Persist immediately: the engine can outlive `ui.run()` through the
            // drag-and-drop handler, so relying on Drop alone could lose the choice.
            self.save_settings_if_dirty();
        }
    }

    pub fn set_preset(&mut self, preset: Preset) {
        self.preset = preset;
        if preset != Preset::Custom {
            self.custom_quality = Preset::quality_from_preset(preset);
        }
        self.mark_dirty();
    }

    pub fn set_custom_quality(&mut self, quality: u8) {
        self.custom_quality = quality.clamp(0, 100);
        if self.preset != Preset::Custom {
            self.preset = Preset::Custom;
        }
        self.mark_dirty();
    }

    pub fn log(&mut self, msg: &str) {
        self.log_lines.push(format!("[{}] {}", now_hms(), msg));
        if self.log_lines.len() > 500 {
            let overflow = self.log_lines.len() - 500;
            self.log_lines.drain(0..overflow);
        }
    }
}

impl Drop for ConversionEngine {
    fn drop(&mut self) {
        self.save_settings_if_dirty();
    }
}

/// Helper: current time as HH:MM:SS
fn now_hms() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let dur = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = dur.as_secs();
    let (h, m, s) = ((secs / 3600) % 24, (secs / 60) % 60, secs % 60);
    format!("{:02}:{:02}:{:02}", h, m, s)
}

/// Helper: extract file name from path
fn file_name_lossy(path: &str) -> String {
    Path::new(path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_theme_uses_the_default() {
        let settings: Settings = serde_json::from_str("{}").expect("empty settings");
        assert_eq!(settings.theme, crate::themes::DEFAULT_THEME);
    }

    #[test]
    fn theme_is_serialized_with_the_other_settings() {
        let settings = Settings {
            theme: "Ocean".to_string(),
            ..Default::default()
        };
        let json = serde_json::to_string(&settings).expect("serialize settings");
        assert!(json.contains("\"theme\":\"Ocean\""), "{json}");
    }

    #[test]
    fn theme_survives_a_settings_file_round_trip() {
        let dir = std::env::temp_dir().join(format!(
            "fileconverter-settings-round-trip-{}",
            std::process::id()
        ));
        let path = dir.join("settings.json");
        let settings = Settings {
            theme: "Sakura".to_string(),
            ..Default::default()
        };

        settings.save_to(&path);
        let loaded = Settings::load_from(&path).expect("settings file should load again");
        assert_eq!(loaded.theme, "Sakura");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
