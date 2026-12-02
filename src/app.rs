use crate::converter::{convert_file, Preset};
use crate::ffmpeg::{find_ffmpeg, find_ffprobe};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Instant;

// Design tokens (UI polish phase 1)
fn ui_bg() -> egui::Color32 { egui::Color32::from_rgb(18, 20, 27) }
fn ui_surface() -> egui::Color32 { egui::Color32::from_rgb(26, 30, 40) }
fn ui_border() -> egui::Color32 { egui::Color32::from_rgb(40, 46, 60) }
fn ui_accent() -> egui::Color32 { egui::Color32::from_rgb(0, 150, 255) }
fn ui_error() -> egui::Color32 { egui::Color32::from_rgb(255, 92, 92) }
fn ui_button() -> egui::Color32 { egui::Color32::from_rgb(48, 54, 70) }
fn ui_success() -> egui::Color32 { egui::Color32::from_rgb(46, 204, 113) }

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
struct Settings {
    #[serde(default)]
    last_input_path: Option<String>,
    #[serde(default)]
    last_output_dir: Option<String>,
    #[serde(default)]
    last_target_format: String,
    #[serde(default)]
    last_preset: String,
    #[serde(default = "default_true")]
    show_images: bool,
    #[serde(default = "default_true")]
    show_videos: bool,
    #[serde(default = "default_true")]
    show_audio: bool,
    #[serde(default)]
    skip_existing: bool,
    #[serde(default)]
    strip_metadata: bool,
    #[serde(default)]
    two_pass: bool,
    #[serde(default)]
    use_hw: bool,
    #[serde(default)]
    hw_accel: String,
    #[serde(default = "default_custom_quality")]
    last_custom_quality: u8,
}

fn default_true() -> bool {
    true
}

fn default_custom_quality() -> u8 {
    50
}

impl Settings {
    fn load() -> Self {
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

    fn save(&self) {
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

/// Messages sent from the conversion thread back to the UI.
enum Msg {
    Progress(f64),
    Status(String),
    BatchFinished(usize, Result<(), String>),
}

pub struct FileConverterApp {
    input_paths: Vec<String>,
    output_dir: String,
    output_name_pattern: String,
    target_format: String,
    preset: Preset,
    status: String,
    progress: f32,
    is_converting: bool,
    cancelling: bool,
    log: Vec<String>,
    rx: Option<mpsc::Receiver<Msg>>,
    ffmpeg_path: Option<String>,
    ffprobe_path: Option<String>,
    ffmpeg_checked: bool,
    cancel_flag: Option<std::sync::Arc<AtomicBool>>,
    last_repaint: Instant,
    settings: Settings,
    last_dropped_path: HashSet<String>,
    show_images: bool,
    show_videos: bool,
    show_audio: bool,
    input_category: Option<&'static str>,
    settings_dirty: bool,
    skip_existing: bool,
    strip_metadata: bool,
    two_pass: bool,
    use_hw: bool,
    hw_accel: String,
    custom_quality: u8,
    overwrite_pending: bool,
    batch_queue: Vec<(String, String, String)>,
    batch_index: usize,
    batch_total: usize,
    file_targets: HashMap<String, String>,
}

impl FileConverterApp {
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
        let _input_path = settings.last_input_path.clone().unwrap_or_default();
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
            status: "Ready".to_string(),
            progress: 0.0,
            is_converting: false,
            cancelling: false,
            log: Vec::new(),
            rx: None,
            ffmpeg_path: None,
            ffprobe_path: None,
            ffmpeg_checked: false,
            cancel_flag: None,
            last_repaint: Instant::now(),
            settings,
            last_dropped_path: HashSet::new(),
            show_images,
            show_videos,
            show_audio,
            input_category: None,
            settings_dirty: false,
            custom_quality,
            skip_existing,
            strip_metadata,
            two_pass,
            use_hw,
            hw_accel,
            overwrite_pending: false,
            batch_queue: Vec::new(),
            batch_index: 0,
            batch_total: 0,
            file_targets: HashMap::new(),
        }
    }

    fn mark_dirty(&mut self) {
        self.settings_dirty = true;
    }

    fn save_settings_if_dirty(&mut self) {
        if !self.settings_dirty {
            return;
        }
        self.settings_dirty = false;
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

    fn log(&mut self, msg: &str) {
        let entry = format!("[{}] {}", now_hms(), msg);
        self.log.push(entry);
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }

    fn check_ffmpeg(&mut self) {
        if self.ffmpeg_checked {
            return;
        }
        self.ffmpeg_checked = true;
        self.ffmpeg_path = find_ffmpeg();
        self.ffprobe_path = find_ffprobe();

        // Fall back to ffmpeg/ffprobe shipped next to the executable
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
            self.status = "Ready".to_string();
        } else {
            self.log("WARNING: ffmpeg or ffprobe not found on PATH");
            self.status = "ffmpeg not found - install it first".to_string();
        }
    }

    fn suggest_output(&mut self) {
        if self.input_paths.is_empty() {
            return;
        }
        // Suggest output directory as the directory of the first input file,
        // but keep a directory the user has already chosen.
        if self.output_dir.is_empty() {
            if let Some(parent) = Path::new(&self.input_paths[0]).parent() {
                self.output_dir = parent.to_string_lossy().to_string();
            }
        }
        self.mark_dirty();
    }

    fn set_input_and_suggest(&mut self, path: String) {
        if !self.input_paths.contains(&path) {
            self.input_paths.push(path.clone());
        }
        self.input_category = Some(crate::converter::file_category(&path));
        self.suggest_output();
        self.auto_select_format_for_file(&path);
        self.file_targets.insert(path.clone(), self.target_format.clone());
        self.log(&format!("Added input: {}", file_name_lossy(&path)));
    }

    /// Suggest output path for a single file within the batch
    fn suggest_output_for_file_with_target(&self, input_file: &str, target_format: &str) -> String {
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

    fn filtered_formats(&self) -> Vec<(&'static str, &'static str)> {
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

    fn auto_select_format_for_file(&mut self, path: &str) {
        let input_cat = crate::converter::file_category(path);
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

    /// Returns formats filtered by both category toggles AND the input file's category.
    fn filtered_formats_for_category(&self, input_category: &str) -> Vec<(&'static str, &'static str)> {
        ALL_FORMATS
            .iter()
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

    fn start_conversion(&mut self) {
        if self.input_paths.is_empty() {
            self.status = "Please select at least one input file".to_string();
            return;
        }
        if self.output_dir.is_empty() {
            self.status = "Please specify an output directory".to_string();
            return;
        }

        // Build batch queue: input -> output path pairs with per-file target format
        let mut queue: Vec<(String, String, String)> = Vec::new();
        for input in &self.input_paths {
            let target = self.file_targets.get(input).cloned().unwrap_or_else(|| self.target_format.clone());
            let output = self.suggest_output_for_file_with_target(input, &target);
            queue.push((input.clone(), output, target));
        }

        // Check if any output files exist (overwrite confirmation).
        // Checked before applying the skip filter so users are still prompted to overwrite.
        let overwrite_confirmed = self.overwrite_pending;
        if !overwrite_confirmed {
            let existing: Vec<&String> = queue.iter().filter(|(_, out, _)| Path::new(out).exists()).map(|(_, out, _)| out).collect();
            if !existing.is_empty() {
                self.overwrite_pending = true;
                self.status = format!(
                    "{} output file(s) exist. Click 'Convert All' again to overwrite.",
                    existing.len()
                );
                for out in existing {
                    self.log(&format!("Output exists: {} — click Convert All to confirm overwrite", out));
                }
                return;
            }
        }
        self.overwrite_pending = false;

        // Skip already-converted files if requested (unless overwrite was just confirmed)
        if self.skip_existing && !overwrite_confirmed {
            queue.retain(|(_, out, _)| !Path::new(out).exists());
        }

        if self.ffmpeg_path.is_none() {
            self.status = "ffmpeg not found on this system".to_string();
            self.log("✗ ffmpeg not found - cannot convert");
            return;
        }
        if self.ffprobe_path.is_none() {
            self.status = "ffprobe not found on this system".to_string();
            self.log("✗ ffprobe not found - cannot convert");
            return;
        }

        self.batch_queue = queue;
        self.batch_index = 0;
        self.batch_total = self.batch_queue.len();

        let cancel_flag = std::sync::Arc::new(AtomicBool::new(false));
        self.cancel_flag = Some(cancel_flag.clone());
        self.cancelling = false;

        self.is_converting = true;
        self.progress = 0.0;
        self.last_repaint = Instant::now();

        self.start_next_batch_file();
    }

    /// Starts converting the next file in the batch queue
    fn start_next_batch_file(&mut self) {
        if self.batch_index >= self.batch_queue.len() {
            // All done
            self.reset_after_conversion();
            self.status = "Batch conversion complete".to_string();
            self.progress = 100.0;
            self.log("✓ All batch conversions finished");
            self.mark_dirty();
            return;
        }

        let (input, output, _target) = self.batch_queue[self.batch_index].clone();
        let preset = self.preset;
        let custom_quality = self.custom_quality;
        let strip_metadata = self.strip_metadata;
        let two_pass = self.two_pass;
        let use_hw = self.use_hw;
        let hw_accel = self.hw_accel.clone();
        let ffmpeg_clone = self.ffmpeg_path.as_ref().unwrap().clone();
        let ffprobe_clone = self.ffprobe_path.as_ref().unwrap().clone();
        let cancel_flag = self.cancel_flag.as_ref().unwrap().clone();

        self.status = format!("File {} of {}: {}", self.batch_index + 1, self.batch_total, file_name_lossy(&input));
        self.progress = 0.0;
        self.log(&format!(
            "Starting: {} → {}",
            file_name_lossy(&input),
            file_name_lossy(&output),
        ));

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);

        let app_batch_index = self.batch_index;
        thread::spawn(move || {
            let mut on_progress = |pct: f64, line: &str| {
                if cancel_flag.load(Ordering::Relaxed) {
                    return;
                }
                let _ = tx.send(Msg::Progress(pct));
                if pct >= 100.0 {
                    let _ = tx.send(Msg::Status("Complete".to_string()));
                } else {
                    let _ = tx.send(Msg::Status(format!("Converting... {:.0}%", pct)));
                }
                let _ = line;
            };

            let result = convert_file(
                &ffmpeg_clone,
                &ffprobe_clone,
                &input,
                &output,
                preset,
                custom_quality,
                strip_metadata,
                two_pass,
                use_hw,
                &hw_accel,
                &cancel_flag,
                &mut on_progress,
            );

            if !cancel_flag.load(Ordering::Relaxed) {
                let _ = tx.send(Msg::BatchFinished(app_batch_index, result));
            } else {
                let _ = tx.send(Msg::BatchFinished(app_batch_index, Err("Cancelled".to_string())));
            }
        });
    }

    fn cancel_conversion(&mut self) {
        if let Some(flag) = &self.cancel_flag {
            flag.store(true, Ordering::Relaxed);
        }
        self.cancelling = true;
        self.status = "Cancelling...".to_string();
        self.log("Cancellation requested");
        // is_converting stays true until the worker thread reports Finished,
        // so the Convert button cannot be re-clicked mid-cleanup.
    }

    fn reset_after_conversion(&mut self) {
        self.is_converting = false;
        self.cancelling = false;
        self.cancel_flag = None;
        self.rx = None;
        self.overwrite_pending = false;
        self.batch_queue.clear();
        self.batch_index = 0;
        self.batch_total = 0;
    }

    fn handle_drag_and_drop(&mut self, ctx: &egui::Context) {
        let hovered = ctx.input(|i| i.raw.hovered_files.clone());
        if hovered.is_empty() {
            return;
        }

        for file in hovered {
            if let Some(path) = &file.path {
                let path_str = path.to_string_lossy().to_string();
                if path.is_file() && self.last_dropped_path.insert(path_str.clone()) {
                    // set_input_and_suggest calls auto_select_format_for_file internally;
                    // do not call it twice with stale input_category.
                    self.set_input_and_suggest(path_str);
                }
            }
        }
    }

    fn render_drag_zone(&mut self, ui: &mut egui::Ui, _ctx: &egui::Context) {
        let desired_size = egui::vec2(340.0, 180.0);
        let (rect, response) = ui.allocate_exact_size(desired_size, egui::Sense::click_and_drag());
        let is_hovering = response.hovered();

        let painter = ui.painter();

        let bg = if is_hovering {
            egui::Color32::from_rgba_premultiplied(0, 150, 255, 80)
        } else {
            egui::Color32::from_rgba_premultiplied(30, 40, 55, 100)
        };
        let t = _ctx.input(|i| i.time) as f32;
        let pulse = 0.55 + 0.45 * (0.5 + 0.5 * (t * 2.0).fract());
        let border = if is_hovering {
            egui::Stroke::new(2.0_f32, egui::Color32::from_rgba_premultiplied(0, 150, 255, (pulse * 255.0) as u8))
        } else {
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_premultiplied(60, 70, 90, (0.85 * 255.0) as u8))
        };

        painter.rect_filled(rect, 12.0, bg);
        if is_hovering {
            painter.rect_filled(rect, 12.0, egui::Color32::from_rgba_premultiplied(0, 150, 255, 45));
        }
        painter.rect_stroke(rect, 12.0, border);

        ui.vertical_centered(|ui| {
            ui.add_space(20.0);
            ui.label(
                egui::RichText::new("📁 Drop Files Here")
                    .size(24.0)
                    .strong()
                    .color(egui::Color32::WHITE),
            );
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Drag & drop images, videos, or audio")
                    .size(14.0)
                    .color(egui::Color32::from_rgb(180, 180, 180)),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("PNG • JPG • WEBP • BMP • MP4 • MKV • WEBM • AVI • MOV • MP3 • WAV • FLAC • OGG")
                    .size(11.0)
                    .color(egui::Color32::from_rgb(120, 140, 160)),
            );
            ui.add_space(20.0);
        });

        if response.clicked() {
            self.pick_input();
        }
        // Drag-and-drop is handled in update() to avoid duplicate processing
    }

    fn pick_input(&mut self) {
        if let Some(paths) = rfd::FileDialog::new()
            .add_filter("Supported files", &[
                "jpg", "jpeg", "png", "webp", "bmp", "tiff", "tif", "gif", "ico", "heic", "avif",
                "mp4", "mkv", "webm", "avi", "mov", "wmv", "flv", "m4v", "mpeg", "mpg", "ts", "m2ts",
                "mp3", "wav", "flac", "ogg", "aac", "m4a", "opus", "wma",
            ])
            .add_filter("All files", &["*"])
            .pick_files()
        {
            for path in paths {
                self.set_input_and_suggest(path.to_string_lossy().to_string());
            }
        }
    }

    fn pick_output(&mut self) {
        if let Some(path) = rfd::FileDialog::new().pick_folder() {
            self.output_dir = path.to_string_lossy().to_string();
            self.log(&format!("Output directory set to: {}", self.output_dir));
            self.mark_dirty();
        }
    }

    fn pick_input_folder(&mut self) {
        if let Some(path) = rfd::FileDialog::new().pick_folder() {
            let dir = path.to_string_lossy().to_string();
            self.add_folder(&dir);
        }
    }

    fn add_folder(&mut self, dir: &str) {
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
            let cat = crate::converter::file_category(&path_str);
            if cat == "unknown" {
                continue;
            }
            let ext = Path::new(&path_str).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            let supported = crate::converter::is_supported_output(&ext);
            if supported {
                files.push(path_str);
            }
        }
        if files.is_empty() {
            self.log("No supported media files found in folder");
            return;
        }
        for f in &files {
            self.set_input_and_suggest(f.clone());
        }
        self.status = format!("Added {} file(s) from folder", files.len());
    }
}

impl eframe::App for FileConverterApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        for arg in std::env::args().skip(1) {
            let path = arg.trim().to_string();
            if !path.is_empty() && !path.starts_with('-') {
                self.set_input_and_suggest(path);
                break;
            }
        }

        if self.is_converting && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.cancel_conversion();
        }

        self.handle_drag_and_drop(ctx);

        if let Some(rx) = self.rx.take() {
            let mut finished = false;
            let mut rx_reinserted = false;
            loop {
                match rx.try_recv() {
                    Ok(Msg::Progress(pct)) => {
                        self.progress = pct as f32;
                    }
                    Ok(Msg::Status(s)) => {
                        self.status = s;
                    }
                    Ok(Msg::BatchFinished(batch_idx, result)) => {
                        if self.cancelling {
                            self.status = "Cancelled".to_string();
                            self.log("Batch conversion cancelled");
                            self.cancelling = false;
                            self.reset_after_conversion();
                        } else {
                            match result {
                                Ok(()) => {
                                    self.log(&format!(
                                        "✓ File {} of {} finished",
                                        batch_idx + 1,
                                        self.batch_total
                                    ));
                                }
                                Err(e) => {
                                    self.log(&format!("✗ File {} failed: {}", batch_idx + 1, e));
                                }
                            }
                            // Move to next file in batch
                            self.batch_index += 1;
                            if self.batch_index < self.batch_queue.len() {
                                self.start_next_batch_file();
                                rx_reinserted = true;
                                break;
                            } else {
                                // All done
                                self.reset_after_conversion();
                                self.status = "Batch conversion complete".to_string();
                                self.progress = 100.0;
                                self.log("✓ All batch conversions finished");
                                finished = true;
                            }
                        }
                        self.mark_dirty();
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        finished = true;
                        self.reset_after_conversion();
                        break;
                    }
                }
            }
            if !finished && !rx_reinserted {
                self.rx = Some(rx);
            }
        }

        if self.is_converting && self.last_repaint.elapsed().as_millis() > 16 {
            ctx.request_repaint();
            self.last_repaint = Instant::now();
        }

        self.check_ffmpeg();

        egui::TopBottomPanel::top("header")
            .frame(egui::Frame {
                fill: ui_surface(),
                stroke: egui::Stroke::new(1.0_f32, ui_border()),
                ..Default::default()
            })
            .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let logo_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(26.0, 26.0));
                let painter = ui.painter();
                painter.rect_filled(logo_rect, 7.0, ui_accent());
                painter.rect_stroke(logo_rect, 7.0, egui::Stroke::new(1.0_f32, ui_border()));
                ui.add_space(8.0);
                ui.heading("File Converter");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(10.0);
                    ui.checkbox(&mut self.show_audio, "🔊 Audio")
                        .on_hover_text("Include audio track when converting videos")
                        .changed()
                        .then(|| self.mark_dirty());
                    ui.add_space(6.0);
                    ui.checkbox(&mut self.skip_existing, "⏭ Skip existing")
                        .on_hover_text("Skip conversion if the output file already exists")
                        .changed()
                        .then(|| self.mark_dirty());
                    ui.add_space(6.0);
                    ui.checkbox(&mut self.strip_metadata, "🧹 Strip metadata")
                        .on_hover_text("Strip metadata from converted files")
                        .changed()
                        .then(|| self.mark_dirty());
                    ui.add_space(6.0);
                    ui.checkbox(&mut self.two_pass, "🔁 Two-pass encoding")
                        .on_hover_text("Use two-pass encoding for better quality")
                        .changed()
                        .then(|| self.mark_dirty());
                    ui.add_space(6.0);
                    ui.checkbox(&mut self.use_hw, "⚙️ Hardware acceleration")
                        .on_hover_text("Use hardware-accelerated encoder")
                        .changed()
                        .then(|| self.mark_dirty());
                    ui.add_space(6.0);
                    ui.label("HW encoder:");
                    ui.add_enabled(!self.is_converting, egui::TextEdit::singleline(&mut self.hw_accel).desired_width(150.0));
                    ui.add_space(6.0);
                    ui.checkbox(&mut self.show_videos, "🎬 Video")
                        .on_hover_text("Show video format options")
                        .changed()
                        .then(|| self.mark_dirty());
                    ui.add_space(6.0);
                    ui.checkbox(&mut self.show_images, "🖼️ Image")
                        .on_hover_text("Show image format options")
                        .changed()
                        .then(|| self.mark_dirty());
                    ui.add_space(10.0);
                    let ffmpeg_ready = self.ffmpeg_path.is_some() && self.ffprobe_path.is_some();
                    if ffmpeg_ready {
                        ui.label(egui::RichText::new("ffmpeg: ready").small().color(ui_success()));
                    } else {
                        ui.label(egui::RichText::new("ffmpeg: not found").small().color(ui_error()));
                    }
                });
            });
        });

        egui::CentralPanel::default()
            .frame(egui::Frame {
                fill: ui_bg(),
                stroke: egui::Stroke::new(1.0_f32, ui_border()),
                ..Default::default()
            })
            .show(ctx, |ui| {
            // Ambient subtle background
            ui.painter().rect_filled(ui.max_rect(), 12.0, egui::Color32::from_rgb(20, 23, 32));

            // Wrap everything in a ScrollArea so content scrolls when window is small
            egui::ScrollArea::vertical()
                .id_salt("main_scroll")
                .show(ui, |ui| {
                    // Center content horizontally with a max width using a centered layout
                    let max_content_width = 620.0;
                    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                        ui.set_max_width(max_content_width);
                        ui.add_space(8.0);

                        // Header title with subtle separator
                        ui.vertical_centered(|ui| {
                            ui.heading(egui::RichText::new("File Converter").size(28.0).strong());
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new("Convert images, videos, and audio between formats").small().color(egui::Color32::from_rgb(160, 160, 160)));
                            ui.separator();
                        });
                        ui.add_space(16.0);

                        // Drag & drop zone with visual separation
                        ui.vertical_centered(|ui| {
                            ui.add_space(4.0);
                            self.render_drag_zone(ui, ctx);
                        });
                        ui.add_space(20.0);

                        let available = if self.input_paths.len() > 1 {
                            let cats: std::collections::HashSet<&str> =
                                self.input_paths.iter().map(|p| crate::converter::file_category(p)).collect();
                            if cats.len() > 1 {
                                self.filtered_formats()
                            } else {
                                match &self.input_category {
                                    Some(cat) => self.filtered_formats_for_category(cat),
                                    None => self.filtered_formats(),
                                }
                            }
                        } else {
                            match &self.input_category {
                                Some(cat) => self.filtered_formats_for_category(cat),
                                None => self.filtered_formats(),
                            }
                        };
                        if available.is_empty() {
                            ui.label(egui::RichText::new("No format categories selected — enable Image, Video, or Audio above").color(egui::Color32::from_rgb(255, 100, 100)));
                            ui.add_space(8.0);
                        }

                        egui::Grid::new("form").num_columns(2).spacing([20.0, 10.0]).show(ui, |ui| {
                            ui.label("Input files:");
                            ui.end_row();

                            ui.horizontal(|ui| {
                                if ui.add_enabled(!self.is_converting, egui::Button::new("Add Files…").fill(ui_button())).clicked() {
                                    self.pick_input();
                                }
                                if ui.add_enabled(!self.is_converting, egui::Button::new("Add Folder…").fill(ui_button())).clicked() {
                                    self.pick_input_folder();
                                }
                                if ui.add_enabled(!self.is_converting && !self.input_paths.is_empty(), egui::Button::new("Clear").fill(ui_button())).clicked() {
                                    self.input_paths.clear();
                                    self.output_dir.clear();
                                    self.last_dropped_path.clear();
                                    self.input_category = None;
                                    self.file_targets.clear();
                                }
                            });
                            ui.end_row();

                            if self.input_paths.is_empty() {
                                ui.label(egui::RichText::new("No files selected").small().color(egui::Color32::from_rgb(150, 150, 150)));
                            } else {
                                for (i, path) in self.input_paths.iter().enumerate() {
                                    ui.label(egui::RichText::new(format!("{}", file_name_lossy(path))).small());
                                    if i < self.input_paths.len() - 1 {
                                        ui.label(egui::RichText::new(",").small());
                                    }
                                }
                            }
                            ui.end_row();

                            ui.label("Convert to:");
                            ui.add_enabled_ui(!self.is_converting, |ui| {
                                egui::ComboBox::from_id_salt("format")
                                    .selected_text(format!(
                                        "{} ({})",
                                        format_label(&self.target_format),
                                        self.target_format.to_uppercase()
                                    ))
                                    .show_ui(ui, |ui| {
                                        let mut changed = false;
                                        for (ext, label) in &available {
                                            if ui.selectable_value(&mut self.target_format, ext.to_string(), *label).changed() {
                                                changed = true;
                                            }
                                        }
                                        if changed {
                                            self.suggest_output();
                                            for v in self.file_targets.values_mut() {
                                                *v = self.target_format.clone();
                                            }
                                        }
                                    });
                            });
                            ui.end_row();

                            ui.label("Quality preset:");
                            ui.add_enabled_ui(!self.is_converting, |ui| {
                                let mut changed = false;
                                if ui.radio_value(&mut self.preset, Preset::Small, "Small").changed() {
                                    self.custom_quality = Preset::quality_from_preset(Preset::Small);
                                    changed = true;
                                }
                                if ui.radio_value(&mut self.preset, Preset::Medium, "Medium").changed() {
                                    self.custom_quality = Preset::quality_from_preset(Preset::Medium);
                                    changed = true;
                                }
                                if ui.radio_value(&mut self.preset, Preset::High, "High").changed() {
                                    self.custom_quality = Preset::quality_from_preset(Preset::High);
                                    changed = true;
                                }
                                if ui.radio_value(&mut self.preset, Preset::Max, "Max").changed() {
                                    self.custom_quality = Preset::quality_from_preset(Preset::Max);
                                    changed = true;
                                }
                                if ui.radio_value(&mut self.preset, Preset::Custom, "Custom").changed() {
                                    changed = true;
                                }
                                if changed {
                                    self.mark_dirty();
                                }
                            });
                            ui.end_row();

                            // Quality slider (only active for Custom preset)
                            ui.label("Quality (0–100):");
                            ui.add_enabled_ui(
                                !self.is_converting && self.preset == Preset::Custom,
                                |ui| {
                                    if ui
                                        .add(
                                            egui::Slider::new(&mut self.custom_quality, 0..=100)
                                                .text("quality"),
                                        )
                                        .changed()
                                    {
                                        self.mark_dirty();
                                    }
                                },
                            );
                            ui.end_row();

                            ui.label("Output name pattern:");
                            ui.add_enabled(!self.is_converting, egui::TextEdit::singleline(&mut self.output_name_pattern).desired_width(350.0));
                            ui.end_row();

                            ui.label("Output directory:");
                            ui.horizontal(|ui| {
                                ui.add_enabled(
                                    !self.is_converting,
                                    egui::TextEdit::singleline(&mut self.output_dir).desired_width(350.0),
                                );
                                if ui.add_enabled(!self.is_converting, egui::Button::new("Browse…").fill(ui_button())).clicked() {
                                    self.pick_output();
                                }
                            });
                            ui.end_row();
                        });

                        // Per-file target format selection
                        for (i, path) in self.input_paths.iter().enumerate() {
                            let cat = crate::converter::file_category(path);
                            let avail = self.filtered_formats_for_category(cat);
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(file_name_lossy(path)).small());
                                let mut val = self.file_targets.get(path).cloned().unwrap_or_else(|| self.target_format.clone());
                                let mut changed = false;
                                egui::ComboBox::from_id_salt(("per_file_format", i))
                                    .selected_text(format!("{} ({})", format_label(&val), val.to_uppercase()))
                                    .show_ui(ui, |ui| {
                                        for (ext, label) in &avail {
                                            if ui.selectable_value(&mut val, ext.to_string(), *label).changed() {
                                                changed = true;
                                            }
                                        }
                                    });
                                if changed {
                                    self.file_targets.insert(path.clone(), val.clone());
                                }
                            });
                        }

                        ui.separator();

                        let btn_label = if self.batch_total > 1 {
                            format!("Convert All ({} files)", self.batch_total)
                        } else {
                            "Convert File".to_string()
                        };
                        let mut convert_btn = egui::Button::new(btn_label).fill(ui_accent());
                        if self.overwrite_pending {
                            convert_btn = convert_btn.fill(egui::Color32::from_rgb(200, 50, 50));
                            ui.label(egui::RichText::new("⚠️ Output file(s) exist — click Convert again to overwrite").color(ui_error()));
                        }
                        let convert_resp = ui.add_enabled(!self.is_converting && !self.input_paths.is_empty(), convert_btn);
                        if convert_resp.hovered() {
                            ui.painter().rect_filled(convert_resp.rect, 8.0, egui::Color32::from_rgba_premultiplied(0, 150, 255, 60));
                        }
                        if convert_resp.clicked() {
                            self.start_conversion();
                        }

                        if self.is_converting {
                            if ui.add(egui::Button::new("Cancel Conversion").fill(ui_error())).clicked() {
                                self.cancel_conversion();
                            }
                            ui.label(egui::RichText::new("Press Esc to cancel").small().color(egui::Color32::from_rgb(150, 150, 150)));
                        }

                        if self.is_converting {
                            ui.add_space(10.0);
                            let progress_resp = ui.add(egui::ProgressBar::new(self.progress).fill(ui_accent()).show_percentage());
                            let painter = ui.painter();
                            let rect = progress_resp.rect;
                            let fill_w = rect.width() * self.progress.clamp(0.0, 1.0);
                            let fill_rect = egui::Rect::from_min_size(rect.min, egui::vec2(fill_w, rect.height()));
                            let t = ctx.input(|i| i.time) as f32;
                            let phase = (t * 2.0).fract();
                            let shimmer_a = (phase * 2.0).min(1.0) * 0.25;
                            if fill_w > 0.0 {
                                painter.rect_filled(fill_rect, 6.0, egui::Color32::from_rgba_premultiplied(255, 255, 255, (shimmer_a * 255.0) as u8));
                            }
                            ui.spinner();
                            let (pill_rect, _) = ui.allocate_exact_size(egui::vec2(240.0, 28.0), egui::Sense::hover());
                            let pill_painter = ui.painter();
                            pill_painter.rect_filled(pill_rect, 14.0, egui::Color32::from_rgba_premultiplied(0, 150, 255, 40));
                            pill_painter.rect_stroke(pill_rect, 14.0, egui::Stroke::new(1.0_f32, ui_border()));
                            ui.label(&self.status);
                        }

                        ui.separator();

                        ui.label("Log:");
                        egui::ScrollArea::vertical()
                            .id_salt("log_scroll")
                            .max_height(150.0)
                            .show(ui, |ui| {
                                for entry in &self.log {
                                    let entry_color = if entry.contains('✓') { ui_success() } else if entry.contains('✗') { ui_error() } else { egui::Color32::from_rgb(150, 150, 150) };
                                    ui.label(egui::RichText::new(entry).small().monospace().color(entry_color));
                                }
                            });
                    });
                });

        });

        self.save_settings_if_dirty();
}

} // Close impl eframe::App for FileConverterApp

fn format_label(ext: &str) -> &'static str {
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

fn now_hms() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let dur = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = dur.as_secs();
    let h = (secs / 3600) % 24;
    let m = (secs / 60) % 60;
    let s = secs % 60;
    format!("{:02}:{:02}:{:02}", h, m, s)
}

fn file_name_lossy(path: &str) -> String {
    Path::new(path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}
