// Engine module: non-UI logic for the file converter
// No egui or slint dependencies

use crate::converter::{convert_file, file_category, is_supported_output, Preset};
use crate::ffmpeg::{find_ffmpeg, find_ffprobe, get_duration, run_ffmpeg_with_progress};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;

// Shared format definitions: (extension, label, category)
pub(crate) const ALL_FORMATS: &[(&str, &str, &str)] = &[
    ("png", "Image → PNG", "image"),
    ("jpg", "Image → JPG", "image"),
    ("webp", "Image → WEBP", "image"),
    ("bmp", "Image → BMP", "image"),
    ("gif", "Image → GIF", "image"),
    ("tiff", "Image → TIFF", "image"),
    ("heic", "Image → HEIC", "image"),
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

/// User settings persisted to disk.
#[derive(serde::Serialize, serde::Deserialize, Default, Clone)]
pub struct Settings {
    #[serde(default)]
    pub last_input_path: Option<String>,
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
}

fn default_true() -> bool { true }
fn default_custom_quality() -> u8 { 50 }

impl Settings {
    pub fn load() -> Self {
        if let Some(config_dir) = dirs::config_dir() {
            let settings_dir = config_dir.join("FileConverter");
            let settings_file = settings_dir.join("settings.json");
            if let Ok(data) = std::fs::read_to_string(&settings_file) {
                if let Ok(s) = serde_json::from_str(&data) {
                    return s;
                }
            }
        }
        Settings {
            show_images: true,
            show_videos: true,
            show_audio: true,
            last_custom_quality: 50,
            skip_existing: true,
            ..Default::default()
        }
    }

    pub fn save(&self) {
        if let Some(config_dir) = dirs::config_dir() {
            let settings_dir = config_dir.join("FileConverter");
            let _ = std::fs::create_dir_all(&settings_dir);
            let settings_file = settings_dir.join("settings.json");
            if let Ok(data) = serde_json::to_string_pretty(self) {
                let _ = std::fs::write(&settings_file, data);
            }
        }
    }
}

/// File entry in the conversion queue
#[derive(Debug, Clone)]
pub struct FileEntry {
    pub input_path: String,
    pub target_format: String,
    pub output_path: String,
    pub category: String,
}

/// Messages sent from the conversion thread back to the UI.
#[derive(Debug, Clone)]
pub enum EngineMsg {
    Progress { file_index: usize, progress: f64 },
    Status { file_index: usize, status: String },
    FileFinished { file_index: usize, result: Result<(), String> },
    BatchFinished { total: usize, succeeded: usize, failed: usize },
    Log(String),
}

pub struct ConversionEngine {
    pub input_paths: Vec<String>,
    pub output_dir: String,
    pub output_name_pattern: String,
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
    batch_queue: Vec<FileEntry>,
    batch_index: usize,
    batch_total: usize,
    pub ffmpeg_path: Option<String>,
    pub ffprobe_path: Option<String>,
    ffmpeg_checked: bool,
    cancel_flag: Option<std::sync::Arc<AtomicBool>>,
    tx: Option<mpsc::Sender<EngineMsg>>,
    rx: Option<mpsc::Receiver<EngineMsg>>,
    settings: Settings,
    settings_dirty: bool,
}

impl ConversionEngine {
    pub fn new() -> Self {
        let settings = Settings::load();
        let preset = match settings.last_preset.as_str() {
            "Small" => Preset::Small,
            "High" => Preset::High,
            "Max" => Preset::Max,
            "Custom" => Preset::Custom,
            _ => Preset::Medium,
        };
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
        let hw_accel = if settings.hw_accel.is_empty() { "auto".to_string() } else { settings.hw_accel.clone() };
        let output_dir = settings.last_output_dir.clone().unwrap_or_default();

        Self {
            input_paths: vec![],
            output_dir,
            output_name_pattern: "{name}".to_string(),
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
            batch_queue: Vec::new(),
            batch_index: 0,
            batch_total: 0,
            ffmpeg_path: None,
            ffprobe_path: None,
            ffmpeg_checked: false,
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

    fn mark_dirty(&mut self) {
        self.settings_dirty = true;
    }

    fn save_settings_if_dirty(&mut self) {
        if !self.settings_dirty {
            return;
        }
        self.settings_dirty = false;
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

        if self.ffmpeg_path.is_some() && self.ffprobe_path.is_some() {
            self.log("ffmpeg and ffprobe found on PATH");
        } else {
            self.log("WARNING: ffmpeg or ffprobe not found on PATH");
        }
    }

    pub fn is_ffmpeg_ready(&self) -> bool {
        self.ffmpeg_path.is_some() && self.ffprobe_path.is_some()
    }

    fn suggest_output(&mut self) {
        if self.input_paths.is_empty() {
            return;
        }
        if self.output_dir.is_empty() {
            if let Some(parent) = Path::new(&self.input_paths[0]).parent() {
                self.output_dir = parent.to_string_lossy().to_string();
            }
        }
        self.mark_dirty();
    }

    fn suggest_output_for_file(&self, input_file: &str, target_format: &str) -> String {
        let stem = Path::new(input_file)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        let ext: String = if target_format.starts_with('.') {
            target_format.to_string()
        } else {
            format!(".{}", target_format)
        };
        let out_name = self.output_name_pattern.replace("{name}", &stem);
        Path::new(&self.output_dir)
            .join(format!("{}{}", out_name, ext))
            .to_string_lossy()
            .to_string()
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
    pub fn add_file(&mut self, path: String) {
        if !self.input_paths.contains(&path) {
            self.input_paths.push(path.clone());
        }
        let cat = file_category(&path);
        self.auto_select_format_for_file(&path);
        self.file_targets.insert(path.clone(), self.target_format.clone());
        self.log(&format!("Added input: {}", file_name_lossy(&path)));
    }

    pub fn remove_file(&mut self, index: usize) {
        if index < self.input_paths.len() {
            let path = self.input_paths.remove(index);
            self.file_targets.remove(&path);
            self.log(&format!("Removed: {}", file_name_lossy(&path)));
        }
    }

    pub fn clear_files(&mut self) {
        self.input_paths.clear();
        self.output_dir.clear();
        self.file_targets.clear();
        self.mark_dirty();
    }

    pub fn add_folder(&mut self, dir: &str) {
        let entries = match std::fs::read_dir(dir) {
            Ok(e) => e,
            Err(_) => {
                self.log("Could not read folder");
                return;
            }
        };
        let mut files: Vec<String> = Vec::new();
        for entry in entries.flatten() {
            let path_str = entry.path().to_string_lossy().to_string();
            let cat = file_category(&path_str);
            if cat == "unknown" {
                continue;
            }
            let ext = Path::new(&path_str).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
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
    }

    pub fn apply_format_to_all(&mut self) {
        for path in &self.input_paths {
            self.file_targets.insert(path.clone(), self.target_format.clone());
        }
    }

    pub fn get_formats_for_file(&self, index: usize) -> Vec<(&'static str, &'static str)> {
        if index >= self.input_paths.len() {
            return vec![];
        }
        let path = &self.input_paths[index];
        let cat = file_category(path);
        self.filtered_formats_for_category(cat)
    }

    pub fn get_file_format(&self, index: usize) -> String {
        if index >= self.input_paths.len() {
            return self.target_format.clone();
        }
        let path = &self.input_paths[index];
        self.file_targets.get(path).cloned().unwrap_or_else(|| self.target_format.clone())
    /// Start the batch conversion
    pub fn start_conversion(&mut self) {
        if self.input_paths.is_empty() {
            if let Some(tx) = &self.tx {
                let _ = tx.send(EngineMsg::Log("[ERROR] Please select at least one input file".to_string()));
            }
            return;
        }
        if self.output_dir.is_empty() {
            if let Some(tx) = &self.tx {
                let _ = tx.send(EngineMsg::Log("[ERROR] Please specify an output directory".to_string()));
            }
            return;
        }

        let mut queue: Vec<FileEntry> = Vec::new();
        for input in &self.input_paths {
            let target = self.file_targets.get(input).cloned().unwrap_or_else(|| self.target_format.clone());
            let output = self.suggest_output_for_file(input, &target);
            queue.push(FileEntry {
                input_path: input.clone(),
                target_format: target,
                output_path: output,
                category: file_category(input),
            });
        }

        let overwrite_confirmed = self.overwrite_pending;
        if !overwrite_confirmed {
            let existing: Vec<&String> = queue.iter().filter(|e| Path::new(&e.output_path).exists()).map(|e| &e.output_path).collect();
            if !existing.is_empty() {
                self.overwrite_pending = true;
                if let Some(tx) = &self.tx {
                    let _ = tx.send(EngineMsg::Log(format!("{} output file(s) exist. Click 'Convert All' again to overwrite.", existing.len())));
                }
                return;
            }
        }
        self.overwrite_pending = false;

        if self.skip_existing && !overwrite_confirmed {
            queue.retain(|e| !Path::new(&e.output_path).exists());
        }

        if self.ffmpeg_path.is_none() {
            if let Some(tx) = &self.tx {
                let _ = tx.send(EngineMsg::Log("[ERROR] ffmpeg not found - cannot convert".to_string()));
            }
            return;
        }
    fn start_next_batch_file(&mut self) {
        if self.batch_index >= self.batch_queue.len() {
            let succeeded = self.batch_queue.iter().filter(|e| Path::new(&e.output_path).exists()).count();
            let failed = self.batch_total - succeeded;
            self.is_converting = false;
            self.cancelling = false;
            self.cancel_flag = None;
            self.batch_queue.clear();
            self.batch_index = 0;
            self.batch_total = 0;
            
            if let Some(tx) = &self.tx {
                let _ = tx.send(EngineMsg::BatchFinished { total: self.batch_total, succeeded, failed });
            }
            self.mark_dirty();
            return;
        }

        let entry = self.batch_queue[self.batch_index].clone();
        let preset = self.preset;
        let custom_quality = self.custom_quality;
        let strip_metadata = self.strip_metadata;
        let two_pass = self.two_pass;
        let use_hw = self.use_hw;
        let hw_accel = self.hw_accel.clone();
        let ffmpeg_clone = self.ffmpeg_path.as_ref().unwrap().clone();
        let ffprobe_clone = self.ffprobe_path.as_ref().unwrap().clone();
        let cancel_flag = self.cancel_flag.as_ref().unwrap().clone();
        let tx = self.tx.as_ref().unwrap().clone();
        let file_index = self.batch_index;

        tx.send(EngineMsg::Status { file_index, status: format!("File {} of {}: {}", file_index + 1, self.batch_total, file_name_lossy(&entry.input_path)) }).ok();
        tx.send(EngineMsg::Progress { file_index, progress: 0.0 }).ok();
        self.log(&format!("Starting: {} → {}", file_name_lossy(&entry.input_path), file_name_lossy(&entry.output_path)));

        thread::spawn(move || {
            let total_duration = get_duration(&ffprobe_clone, &entry.input_path);
            
            let mut last_progress = -1.0;
            let on_progress = |pct: f64, line: &str| {
                if cancel_flag.load(Ordering::Relaxed) {
                    return;
                }
                if (pct - last_progress).abs() >= 0.5 {
                    last_progress = pct;
                    tx.send(EngineMsg::Progress { file_index, progress: pct }).ok();
                }
                let _ = line;
            };

            let result = convert_file(
                &ffmpeg_clone,
                &ffprobe_clone,
                &entry.input_path,
                &entry.output_path,
                preset,
                custom_quality,
                strip_metadata,
                two_pass,
                use_hw,
                &hw_accel,
                &cancel_flag,
                &mut |pct, line| on_progress(pct, line),
            );

            if !cancel_flag.load(Ordering::Relaxed) {
                tx.send(EngineMsg::FileFinished { file_index, result }).ok();
            } else {
                tx.send(EngineMsg::FileFinished { file_index, result: Err("Cancelled".to_string()) }).ok();
            }
        });
    }

    pub fn cancel_conversion(&mut self) {
        if let Some(flag) = &self.cancel_flag {
            flag.store(true, Ordering::Relaxed);
        }
        self.cancelling = true;
        if let Some(tx) = &self.tx {
            let _ = tx.send(EngineMsg::Log("Cancellation requested".to_string()));
/// Helper: current time as HH:MM:SS
fn now_hms() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let dur = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = dur.as_secs();
    let h = (secs / 3600) % 24;
    let m = (secs / 60) % 60;
    let s = secs % 60;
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

/// Get format label for display
pub fn format_label(ext: &str) -> &'static str {
    match ext {
        "png" => "PNG Image",
        "jpg" => "JPEG Image",
        "webp" => "WEBP Image",
        "bmp" => "BMP Image",
        "gif" => "GIF Image",
        "tiff" => "TIFF Image",
        "heic" => "HEIC Image",
        "avif" => "AVIF Image",
        "mp4" => "MP4 Video",
        "mkv" => "Matroska Video",
        "webm" => "WebM Video",
        "avi" => "AVI Video",
        "mov" => "QuickTime Video",
        "mp3" => "MP3 Audio",
        "m4a" => "M4A Audio",
        "aac" => "AAC Audio",
        "opus" => "Opus Audio",
        "wav" => "WAV Audio",
        "flac" => "FLAC Audio",
        "ogg" => "OGG Audio",
        _ => "Unknown",
    }
}
            let _ = tx.send(EngineMsg::Status { file_index: self.batch_index, status: "Cancelling...".to_string() });
        }
    }

    pub fn handle_messages(&mut self) {
        let mut rx = self.take_receiver().unwrap();
        let mut finished = false;
        
        loop {
            match rx.try_recv() {
                Ok(EngineMsg::Progress { file_index, progress }) => {
                }
                Ok(EngineMsg::Status { file_index, status }) => {
                }
                Ok(EngineMsg::FileFinished { file_index, result }) => {
                    match result {
                        Ok(()) => {
                            self.log(&format!("✓ File {} of {} finished", file_index + 1, self.batch_total));
                        }
                        Err(e) => {
                            self.log(&format!("✗ File {} failed: {}", file_index + 1, e));
                        }
                    }
                    self.batch_index += 1;
                    if self.batch_index < self.batch_queue.len() {
                        self.start_next_batch_file();
                    } else {
                        finished = true;
                        break;
                    }
                }
                Ok(EngineMsg::BatchFinished { total, succeeded, failed }) => {
                    self.is_converting = false;
                    self.cancelling = false;
                    self.cancel_flag = None;
                    self.overwrite_pending = false;
                    self.batch_queue.clear();
                    self.batch_index = 0;
                    self.batch_total = 0;
                    self.log(&format!("✓ Batch complete: {} succeeded, {} failed", succeeded, failed));
                    self.mark_dirty();
                    finished = true;
                    break;
                }
                Ok(EngineMsg::Log(msg)) => {
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    finished = true;
                    break;
                }
            }
        }
        
        if !finished {
            self.replace_receiver(rx);
        }
    }
}
        if self.ffprobe_path.is_none() {
            if let Some(tx) = &self.tx {
                let _ = tx.send(EngineMsg::Log("[ERROR] ffprobe not found - cannot convert".to_string()));
            }
            return;
        }

        self.batch_queue = queue;
        self.batch_index = 0;
        self.batch_total = self.batch_queue.len();

        let cancel_flag = std::sync::Arc::new(AtomicBool::new(false));
        self.cancel_flag = Some(cancel_flag.clone());
        self.cancelling = false;

        self.is_converting = true;

        let (tx, rx) = mpsc::channel();
        self.tx = Some(tx.clone());
        self.rx = Some(rx);

        self.start_next_batch_file();
    }
    }

    pub fn set_output_dir(&mut self, dir: String) {
        self.output_dir = dir;
        self.log(&format!("Output directory set to: {}", self.output_dir));
        self.mark_dirty();
    }

    pub fn set_output_name_pattern(&mut self, pattern: String) {
        self.output_name_pattern = pattern;
        self.mark_dirty();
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
        self.mark_dirty();
    }
}
            .filter(|(_, _, cat)| *cat == input_category)
            .filter(|(_, _, cat)| match *cat {
                "image" => self.show_images,
                "video" => self.show_videos,
                "audio" => self.show_audio,
                _ => true,
            })
            .map(|(ext, label, _)| (*ext, *label))
            .collect()
    }

    pub fn auto_select_format_for_file(&mut self, path: &str) {
        let input_cat = file_category(path);
        let mut available = self.filtered_formats_for_category(input_cat);
        if available.is_empty() {
            available = self.filtered_formats();
        }
        if let Some((first_ext, _)) = available.first() {
            if self.target_format != *first_ext {
                self.target_format = first_ext.to_string();
                self.suggest_output();
            }
        }
    }
        self.settings.last_input_path = self.input_paths.first().cloned();
        self.settings.last_output_dir = if self.output_dir.is_empty() {
            None
        } else {
            Some(self.output_dir.clone())
        };
        self.settings.last_target_format = self.target_format.clone();
        self.settings.last_preset = match self.preset {
            Preset::Small => "Small".to_string(),
            Preset::Medium => "Medium".to_string(),
            Preset::High => "High".to_string(),
            Preset::Max => "Max".to_string(),
            Preset::Custom => "Custom".to_string(),
        };
        self.settings.show_images = self.show_images;
        self.settings.show_videos = self.show_videos;
        self.settings.show_audio = self.show_audio;
        self.settings.skip_existing = self.skip_existing;
        self.settings.strip_metadata = self.strip_metadata;
        self.settings.two_pass = self.two_pass;
        self.settings.use_hw = self.use_hw;
        self.settings.hw_accel = self.hw_accel.clone();
        self.settings.last_custom_quality = self.custom_quality;
        self.settings.save();
    }

    fn log(&self, msg: &str) {
        let entry = format!("[{}] {}", now_hms(), msg);
        if let Some(tx) = &self.tx {
            let _ = tx.send(EngineMsg::Log(entry));
        }
    }
}
