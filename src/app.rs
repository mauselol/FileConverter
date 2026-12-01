use crate::converter::{convert_file, validate_paths, Preset};
use crate::ffmpeg::{find_ffmpeg, find_ffprobe};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Instant;

// Shared format definitions: (extension, label, category)
const ALL_FORMATS: &[(&str, &str, &str)] = &[
    ("png", "Image → PNG", "image"),
    ("jpg", "Image → JPG", "image"),
    ("webp", "Image → WEBP", "image"),
    ("bmp", "Image → BMP", "image"),
    ("mp4", "Video → MP4", "video"),
    ("mkv", "Video → MKV", "video"),
    ("webm", "Video → WEBM", "video"),
    ("avi", "Video → AVI", "video"),
    ("mov", "Video → MOV", "video"),
    ("mp3", "Audio → MP3", "audio"),
    ("m4a", "Audio → M4A", "audio"),
    ("wav", "Audio → WAV", "audio"),
    ("flac", "Audio → FLAC", "audio"),
    ("ogg", "Audio → OGG", "audio"),
];

/// User settings persisted to disk.
#[derive(serde::Serialize, serde::Deserialize, Default, Clone)]
struct Settings {
    last_input_path: Option<String>,
    last_target_format: String,
    last_preset: String,
    show_images: bool,
    show_videos: bool,
    show_audio: bool,
    last_custom_quality: u8,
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
    Finished(Result<(), String>),
}

pub struct FileConverterApp {
    input_path: String,
    output_path: String,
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
    last_dropped_path: Option<String>,
    show_images: bool,
    show_videos: bool,
    show_audio: bool,
    input_category: Option<&'static str>,
    settings_dirty: bool,
    custom_quality: u8,
    overwrite_pending: bool,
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
        let input_path = settings.last_input_path.clone().unwrap_or_default();
        let show_images = settings.show_images;
        let show_videos = settings.show_videos;
        let show_audio = settings.show_audio;
        let custom_quality = settings.last_custom_quality;

        Self {
            input_path,
            output_path: String::new(),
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
            last_dropped_path: None,
            show_images,
            show_videos,
            show_audio,
            input_category: None,
            settings_dirty: false,
            custom_quality,
            overwrite_pending: false,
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
        self.settings.last_input_path = if self.input_path.is_empty() {
            None
        } else {
            Some(self.input_path.clone())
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

        if self.ffmpeg_path.is_some() && self.ffprobe_path.is_some() {
            self.log("ffmpeg and ffprobe found on PATH");
            self.status = "Ready".to_string();
        } else {
            self.log("WARNING: ffmpeg or ffprobe not found on PATH");
            self.status = "ffmpeg not found - install it first".to_string();
        }
    }

    fn suggest_output(&mut self) {
        if self.input_path.is_empty() {
            return;
        }
        self.output_path = crate::converter::suggest_output_path(&self.input_path, &self.target_format);
        self.mark_dirty();
    }

    fn set_input_and_suggest(&mut self, path: String) {
        self.input_path = path.clone();
        self.input_category = Some(crate::converter::file_category(&path));
        self.suggest_output();
        self.auto_select_format_for_file(&path);
        self.log(&format!("Selected input: {}", self.input_path));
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
        let available = self.filtered_formats_for_category(input_cat);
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
        if let Err(e) = validate_paths(&self.input_path, &self.output_path) {
            self.status = e;
            return;
        }

        // If output file already exists, ask for confirmation
        if Path::new(&self.output_path).exists() && !self.overwrite_pending {
            self.overwrite_pending = true;
            self.status = format!("Output file exists. Click 'Convert File' again to overwrite.");
            self.log(&format!("Output exists: {} — click Convert again to confirm overwrite", self.output_path));
            return;
        }
        self.overwrite_pending = false;

        let Some(ffmpeg) = &self.ffmpeg_path else {
            self.status = "ffmpeg not found on this system".to_string();
            self.log("✗ ffmpeg not found - cannot convert");
            return;
        };
        let Some(ffprobe) = &self.ffprobe_path else {
            self.status = "ffprobe not found on this system".to_string();
            self.log("✗ ffprobe not found - cannot convert");
            return;
        };

        let input = self.input_path.clone();
        let output = self.output_path.clone();
        let preset = self.preset;
        let custom_quality = self.custom_quality;
        let ffmpeg_clone = ffmpeg.clone();
        let ffprobe_clone = ffprobe.clone();
        let cancel_flag = std::sync::Arc::new(AtomicBool::new(false));
        self.cancel_flag = Some(cancel_flag.clone());
        self.cancelling = false;

        self.is_converting = true;
        self.progress = 0.0;
        self.status = "Converting...".to_string();
        self.last_repaint = Instant::now();
        self.log(&format!(
            "Starting: {} → {}",
            file_name_lossy(&input),
            file_name_lossy(&output),
        ));

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);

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
                &cancel_flag,
                &mut on_progress,
            );

            if !cancel_flag.load(Ordering::Relaxed) {
                let _ = tx.send(Msg::Finished(result));
            } else {
                let _ = tx.send(Msg::Status("Cancelled".to_string()));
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
    }

    fn handle_drag_and_drop(&mut self, ctx: &egui::Context) {
        let hovered = ctx.input(|i| i.raw.hovered_files.clone());
        if hovered.is_empty() {
            return;
        }

        for file in hovered {
            if let Some(path) = &file.path {
                let path_str = path.to_string_lossy().to_string();
                if self.last_dropped_path.as_ref() != Some(&path_str) && path.is_file() {
                    self.last_dropped_path = Some(path_str.clone());
                    // set_input_and_suggest calls auto_select_format_for_file internally;
                    // do not call it twice with stale input_category.
                    self.set_input_and_suggest(path_str);
                }
            }
        }
    }

    fn render_drag_zone(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let desired_size = egui::vec2(340.0, 180.0);
        let (rect, response) = ui.allocate_exact_size(desired_size, egui::Sense::click_and_drag());
        let is_hovering = response.hovered();

        let painter = ui.painter();

        let bg = if is_hovering {
            egui::Color32::from_rgba_premultiplied(0, 150, 255, 80)
        } else {
            egui::Color32::from_rgba_premultiplied(30, 40, 55, 100)
        };
        let border = if is_hovering {
            egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(0, 150, 255))
        } else {
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(60, 70, 90))
        };

        painter.rect_filled(rect, 12.0, bg);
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
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Supported files", &[
                "jpg", "jpeg", "png", "webp", "bmp", "tiff", "gif",
                "mp4", "mkv", "webm", "avi", "mov",
                "mp3", "wav", "flac", "ogg",
            ])
            .add_filter("All files", &["*"])
            .pick_file()
        {
            self.set_input_and_suggest(path.to_string_lossy().to_string());
        }
    }

    fn pick_output(&mut self) {
        let mut dialog = rfd::FileDialog::new();
        let ext = &self.target_format;
        dialog = match ext.as_str() {
            "png" => dialog.add_filter("PNG Image", &["png"]),
            "jpg" | "jpeg" => dialog.add_filter("JPEG Image", &["jpg", "jpeg"]),
            "webp" => dialog.add_filter("WEBP Image", &["webp"]),
            "bmp" => dialog.add_filter("BMP Image", &["bmp"]),
            "mp4" => dialog.add_filter("MP4 Video", &["mp4"]),
            "mkv" => dialog.add_filter("Matroska Video", &["mkv"]),
            "webm" => dialog.add_filter("WebM Video", &["webm"]),
            "avi" => dialog.add_filter("AVI Video", &["avi"]),
            "mov" => dialog.add_filter("QuickTime Video", &["mov"]),
            "mp3" => dialog.add_filter("MP3 Audio", &["mp3"]),
            "wav" => dialog.add_filter("WAV Audio", &["wav"]),
            "flac" => dialog.add_filter("FLAC Audio", &["flac"]),
            "ogg" => dialog.add_filter("OGG Audio", &["ogg"]),
            _ => dialog.add_filter("All files", &["*"]),
        };
        dialog = dialog.set_file_name(&self.output_path);

        if let Some(path) = dialog.save_file() {
            self.output_path = path.to_string_lossy().to_string();
            self.log(&format!("Output set to: {}", self.output_path));
            self.mark_dirty();
        }
    }
}

impl eframe::App for FileConverterApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_drag_and_drop(ctx);

        if let Some(rx) = self.rx.take() {
            let mut finished = false;
            loop {
                match rx.try_recv() {
                    Ok(Msg::Progress(pct)) => {
                        self.progress = pct as f32;
                    }
                    Ok(Msg::Status(s)) => {
                        self.status = s;
                    }
                    Ok(Msg::Finished(result)) => {
                        finished = true;
                        self.reset_after_conversion();
                        if self.cancelling {
                            self.status = "Cancelled".to_string();
                            self.log("Conversion cancelled");
                            self.cancelling = false;
                        } else {
                            match result {
                                Ok(()) => {
                                    self.status = "Conversion complete".to_string();
                                    self.progress = 100.0;
                                    self.log("✓ Conversion finished successfully");
                                }
                                Err(e) => {
                                    self.status = "Conversion failed".to_string();
                                    self.log(&format!("✗ {}", e));
                                }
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
            if !finished {
                self.rx = Some(rx);
            }
        }

        if self.is_converting && self.last_repaint.elapsed().as_millis() > 100 {
            ctx.request_repaint();
            self.last_repaint = Instant::now();
        }

        self.check_ffmpeg();

        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("File Converter");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(10.0);
                    ui.checkbox(&mut self.show_audio, "🔊 Audio")
                        .changed()
                        .then(|| self.mark_dirty());
                    ui.add_space(6.0);
                    ui.checkbox(&mut self.show_videos, "🎬 Video")
                        .changed()
                        .then(|| self.mark_dirty());
                    ui.add_space(6.0);
                    ui.checkbox(&mut self.show_images, "🖼️ Image")
                        .changed()
                        .then(|| self.mark_dirty());
                    ui.add_space(10.0);
                    let ffmpeg_ready = self.ffmpeg_path.is_some() && self.ffprobe_path.is_some();
                    if ffmpeg_ready {
                        ui.label(egui::RichText::new("ffmpeg: ready").small().color(egui::Color32::from_rgb(0, 200, 0)));
                    } else {
                        ui.label(egui::RichText::new("ffmpeg: not found").small().color(egui::Color32::from_rgb(255, 80, 80)));
                    }
                });
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            // Wrap everything in a ScrollArea so content scrolls when window is small
            egui::ScrollArea::vertical()
                .id_salt("main_scroll")
                .show(ui, |ui| {
                    // Center content horizontally with a max width using a centered layout
                    let max_content_width = 620.0;
                    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                        ui.set_max_width(max_content_width);
                        ui.add_space(8.0);
                        ui.vertical_centered(|ui| {
                            ui.add_space(4.0);
                            self.render_drag_zone(ui, ctx);
                        });
                        ui.add_space(12.0);

                        let available = match &self.input_category {
                            Some(cat) => self.filtered_formats_for_category(cat),
                            None => self.filtered_formats(),
                        };
                        if available.is_empty() {
                            ui.label(egui::RichText::new("No format categories selected — enable Image, Video, or Audio above").color(egui::Color32::from_rgb(255, 100, 100)));
                        }

                        ui.vertical_centered(|ui| {
                            ui.heading("File Converter");
                            ui.label("Convert images, videos, and audio between formats");
                            ui.separator();
                        });

                        ui.separator();

                        egui::Grid::new("form").num_columns(2).spacing([20.0, 10.0]).show(ui, |ui| {
                            ui.label("Input file:");
                            ui.horizontal(|ui| {
                                ui.add_enabled(
                                    !self.is_converting,
                                    egui::TextEdit::singleline(&mut self.input_path).desired_width(350.0),
                                );
                                if ui.add_enabled(!self.is_converting, egui::Button::new("Browse…")).clicked() {
                                    self.pick_input();
                                }
                            });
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

                            ui.label("Output file:");
                            ui.horizontal(|ui| {
                                ui.add_enabled(
                                    !self.is_converting,
                                    egui::TextEdit::singleline(&mut self.output_path).desired_width(350.0),
                                );
                                if ui.add_enabled(!self.is_converting, egui::Button::new("Browse…")).clicked() {
                                    self.pick_output();
                                }
                            });
                            ui.end_row();
                        });

                        ui.separator();

                        let mut convert_btn = egui::Button::new("Convert File").fill(egui::Color32::from_rgb(0, 150, 255));
                        if self.overwrite_pending {
                            convert_btn = convert_btn.fill(egui::Color32::from_rgb(200, 50, 50));
                            ui.label(egui::RichText::new("⚠️ Output file exists — click Convert again to overwrite").color(egui::Color32::from_rgb(255, 100, 100)));
                        }
                        if ui.add_enabled(!self.is_converting, convert_btn).clicked() {
                            self.start_conversion();
                        }

                        if self.is_converting {
                            if ui.button("Cancel Conversion").clicked() {
                                self.cancel_conversion();
                            }
                        }

                        if self.is_converting {
                            ui.add_space(10.0);
                            ui.spinner();
                            ui.label(&self.status);
                        }

                        ui.separator();

                        ui.label("Log:");
                        egui::ScrollArea::vertical()
                            .id_salt("log_scroll")
                            .max_height(150.0)
                            .show(ui, |ui| {
                                for entry in &self.log {
                                    ui.label(egui::RichText::new(entry).small().monospace());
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
        "mp4" => "MP4 Video",
        "mkv" => "Matroska Video",
        "webm" => "WebM Video",
        "avi" => "AVI Video",
        "mov" => "QuickTime Video",
        "mp3" => "MP3 Audio",
        "m4a" => "M4A Audio",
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
