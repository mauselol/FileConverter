use crate::converter::Preset;
use crate::engine::{preset_from_name, preset_name, ConversionEngine};
use slint::winit_030::{winit, CustomApplicationHandler, EventResult};
use slint::{ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

slint::include_modules!();

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn SetProcessDpiAwarenessContext(value: isize) -> i32;
}

/// A process without a DPI-aware manifest gets a virtualised view of the screen: winit then
/// reports a scale factor of 1.0 while the renderer draws at the monitor's real scale, so the
/// layout came out twice as large as the window (on a 200% display the UI was clipped and the
/// Convert button fell outside the window). Opting into per-monitor DPI awareness before the
/// window exists keeps layout and rendering on the same scale.
#[cfg(windows)]
fn set_dpi_awareness() {
    const PER_MONITOR_AWARE_V2: isize = -4;
    // SAFETY: takes an integer handle constant, no pointers. Failing because the process is
    // already aware (a manifest, or winit got there first) is harmless.
    unsafe {
        SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2);
    }
}

#[cfg(not(windows))]
fn set_dpi_awareness() {}

pub type EngineRef = Rc<RefCell<ConversionEngine>>;

/// Slint's DropArea only handles in-process drags, so accept files dragged in
/// from the OS through the winit events underneath.
struct FileDropHandler {
    engine: EngineRef,
}

impl CustomApplicationHandler for FileDropHandler {
    fn window_event(
        &mut self,
        _event_loop: &winit::event_loop::ActiveEventLoop,
        _window_id: winit::window::WindowId,
        _winit_window: Option<&winit::window::Window>,
        _slint_window: Option<&slint::Window>,
        event: &winit::event::WindowEvent,
    ) -> EventResult {
        if let winit::event::WindowEvent::DroppedFile(path) = event {
            let mut engine = self.engine.borrow_mut();
            if path.is_dir() {
                engine.add_folder(&path.to_string_lossy());
            } else {
                engine.add_file(path.to_string_lossy().to_string());
            }
            engine.ui_dirty = true;
        }
        EventResult::Propagate
    }
}

/// Create the engine and look for ffmpeg.
pub fn new_engine() -> EngineRef {
    let engine: EngineRef = Rc::new(RefCell::new(ConversionEngine::new()));
    engine.borrow_mut().check_ffmpeg();
    engine
}

/// Files passed on the command line (the Explorer "Convert with File Converter" verb) are
/// queued before the window appears.
fn add_startup_files(engine: &mut ConversionEngine) {
    for arg in std::env::args_os().skip(1) {
        let path = PathBuf::from(&arg);
        if path.is_dir() {
            engine.add_folder(&path.to_string_lossy());
        } else if path.is_file() {
            engine.add_file(path.to_string_lossy().to_string());
        }
    }
}

/// Create the window and wire it to `engine`. Select the backend first.
pub fn new_app(engine: EngineRef) -> MainWindow {
    let ui = MainWindow::new().unwrap();
    setup_callbacks(&ui, engine.clone());
    update_ui(&ui, &engine.borrow());
    ui
}

/// Poll the engine and refresh the view. Polling stops when the timer is dropped.
pub fn start_timer(ui: &MainWindow, engine: EngineRef) -> Timer {
    let timer = Timer::default();
    let ui_weak = ui.as_weak();
    timer.start(TimerMode::Repeated, Duration::from_millis(50), move || {
        let mut engine = engine.borrow_mut();
        let messages = engine.handle_messages();
        let dirty = std::mem::take(&mut engine.ui_dirty);
        if messages || dirty {
            if let Some(ui) = ui_weak.upgrade() {
                update_ui(&ui, &engine);
            }
        }
    });
    timer
}

pub fn run() {
    set_dpi_awareness();
    let engine = new_engine();
    add_startup_files(&mut engine.borrow_mut());

    // Must be selected before the first window is created.
    if let Err(err) = slint::BackendSelector::new()
        .with_winit_custom_application_handler(FileDropHandler {
            engine: engine.clone(),
        })
        .select()
    {
        eprintln!("File drag and drop unavailable: {err}");
    }

    let ui = new_app(engine.clone());
    let _timer = start_timer(&ui, engine);
    ui.run().unwrap();
}

fn setup_callbacks(ui: &MainWindow, engine: EngineRef) {
    // Add files
    {
        let engine = engine.clone();
        let ui_weak = ui.as_weak();
        ui.on_add_files(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let picked = rfd::FileDialog::new()
                .add_filter(
                    "Supported files",
                    &[
                        "jpg", "jpeg", "png", "webp", "bmp", "tiff", "tif", "gif", "ico", "heic",
                        "avif", "mp4", "mkv", "webm", "avi", "mov", "wmv", "flv", "m4v", "mpeg",
                        "mpg", "ts", "m2ts", "mp3", "wav", "flac", "ogg", "aac", "m4a", "opus",
                        "wma",
                    ],
                )
                .add_filter("All files", &["*"])
                .pick_files();
            if let Some(paths) = picked {
                let mut engine = engine.borrow_mut();
                for path in paths {
                    engine.add_file(path.to_string_lossy().to_string());
                }
                update_ui(&ui, &engine);
            }
        });
    }

    // Add folder
    {
        let engine = engine.clone();
        let ui_weak = ui.as_weak();
        ui.on_add_folder(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                let mut engine = engine.borrow_mut();
                engine.add_folder(&path.to_string_lossy());
                update_ui(&ui, &engine);
            }
        });
    }

    // Remove one file
    {
        let engine = engine.clone();
        let ui_weak = ui.as_weak();
        ui.on_remove_file(move |index: i32| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut engine = engine.borrow_mut();
            if index >= 0 {
                engine.remove_file(index as usize);
            }
            update_ui(&ui, &engine);
        });
    }

    // Clear the queue
    {
        let engine = engine.clone();
        let ui_weak = ui.as_weak();
        ui.on_clear_files(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut engine = engine.borrow_mut();
            engine.clear_files();
            update_ui(&ui, &engine);
        });
    }

    // Browse output folder
    {
        let engine = engine.clone();
        let ui_weak = ui.as_weak();
        ui.on_browse_output(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                let mut engine = engine.borrow_mut();
                engine.set_output_dir(path.to_string_lossy().to_string());
                ui.set_output_dir(engine.output_dir.as_str().into());
            }
        });
    }

    // Per-file target format
    {
        let engine = engine.clone();
        let ui_weak = ui.as_weak();
        ui.on_change_file_format(move |index: i32, label: SharedString| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut engine = engine.borrow_mut();
            if index >= 0 {
                engine.set_file_format_by_label(index as usize, label.as_str());
            }
            update_ui(&ui, &engine);
        });
    }

    // Output folder typed by hand
    {
        let engine = engine.clone();
        ui.on_set_output_dir(move |text: SharedString| {
            engine
                .borrow_mut()
                .set_output_dir(text.to_string());
        });
    }

    // Output name pattern
    {
        let engine = engine.clone();
        ui.on_set_output_name_pattern(move |text: SharedString| {
            engine
                .borrow_mut()
                .set_output_name_pattern(text.to_string());
        });
    }

    // Quality preset
    {
        let engine = engine.clone();
        let ui_weak = ui.as_weak();
        ui.on_set_preset(move |name: SharedString| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut engine = engine.borrow_mut();
            engine.set_preset(preset_from_name(name.as_str()));
            ui.set_quality_preset(preset_name(engine.preset).into());
            ui.set_quality_value(engine.custom_quality as f32);
            ui.set_quality_text(format!("{}%", effective_quality(&engine)).into());
        });
    }

    // Custom quality slider
    {
        let engine = engine.clone();
        let ui_weak = ui.as_weak();
        ui.on_set_custom_quality(move |value: f32| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut engine = engine.borrow_mut();
            engine.set_custom_quality(value.round() as u8);
            ui.set_quality_value(engine.custom_quality as f32);
            ui.set_quality_preset(preset_name(engine.preset).into());
            // Without this the percentage next to the bar keeps the old number while
            // the thumb moves (nothing else marks the view dirty during a drag).
            ui.set_quality_text(format!("{}%", effective_quality(&engine)).into());
        });
    }

    // Category toggles
    {
        let engine = engine.clone();
        let ui_weak = ui.as_weak();
        ui.on_toggle_show_images(move |checked: bool| {
            let mut engine = engine.borrow_mut();
            engine.show_images = checked;
            engine.mark_dirty();
            if let Some(ui) = ui_weak.upgrade() {
                update_ui(&ui, &engine);
            }
        });
    }
    {
        let engine = engine.clone();
        let ui_weak = ui.as_weak();
        ui.on_toggle_show_videos(move |checked: bool| {
            let mut engine = engine.borrow_mut();
            engine.show_videos = checked;
            engine.mark_dirty();
            if let Some(ui) = ui_weak.upgrade() {
                update_ui(&ui, &engine);
            }
        });
    }
    {
        let engine = engine.clone();
        let ui_weak = ui.as_weak();
        ui.on_toggle_show_audio(move |checked: bool| {
            let mut engine = engine.borrow_mut();
            engine.show_audio = checked;
            engine.mark_dirty();
            if let Some(ui) = ui_weak.upgrade() {
                update_ui(&ui, &engine);
            }
        });
    }

    // Option toggles
    {
        let engine = engine.clone();
        ui.on_toggle_skip_existing(move |checked: bool| {
            let mut engine = engine.borrow_mut();
            engine.skip_existing = checked;
            engine.mark_dirty();
        });
    }
    {
        let engine = engine.clone();
        ui.on_toggle_strip_metadata(move |checked: bool| {
            let mut engine = engine.borrow_mut();
            engine.strip_metadata = checked;
            engine.mark_dirty();
        });
    }
    {
        let engine = engine.clone();
        ui.on_toggle_two_pass(move |checked: bool| {
            let mut engine = engine.borrow_mut();
            engine.two_pass = checked;
            engine.mark_dirty();
        });
    }
    {
        let engine = engine.clone();
        ui.on_toggle_use_hw(move |checked: bool| {
            let mut engine = engine.borrow_mut();
            engine.use_hw = checked;
            engine.mark_dirty();
        });
    }

    // Start conversion
    {
        let engine = engine.clone();
        let ui_weak = ui.as_weak();
        ui.on_start_conversion(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut engine = engine.borrow_mut();
            engine.start_conversion();
            update_ui(&ui, &engine);
        });
    }

    // Cancel conversion
    {
        let engine = engine.clone();
        let ui_weak = ui.as_weak();
        ui.on_cancel_conversion(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut engine = engine.borrow_mut();
            engine.cancel_conversion();
            update_ui(&ui, &engine);
        });
    }
}

pub fn update_ui(ui: &MainWindow, engine: &ConversionEngine) {
    let items: Vec<FileItem> = engine
        .input_paths
        .iter()
        .enumerate()
        .map(|(i, path)| {
            let format = engine.get_file_format(i);
            let options: Vec<SharedString> = engine
                .get_formats_for_file(i)
                .iter()
                .map(|(_, label)| SharedString::from(*label))
                .collect();
            FileItem {
                index: i as i32,
                name: file_name(path).into(),
                size: format_size(std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)).into(),
                format: format.as_str().into(),
                format_label: crate::engine::option_label(&format).into(),
                format_options: ModelRc::new(VecModel::from(options)),
                progress: engine.file_progress.get(i).copied().unwrap_or(0.0) as f32,
                status: engine
                    .file_status
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| "Waiting".to_string())
                    .into(),
            }
        })
        .collect();

    ui.set_file_list(ModelRc::new(VecModel::from(items)));
    ui.set_is_converting(engine.is_converting);
    ui.set_ffmpeg_ready(engine.is_ffmpeg_ready());
    let quality = effective_quality(engine);
    ui.set_quality_preset(preset_name(engine.preset).into());
    ui.set_quality_value(quality as f32);
    ui.set_quality_text(format!("{}%", quality).into());
    ui.set_queued_text(format!("{} queued", engine.input_paths.len()).into());
    ui.set_output_dir(engine.output_dir.as_str().into());
    ui.set_output_name_pattern(engine.output_name_pattern.as_str().into());
    ui.set_target_format(engine.target_format.as_str().into());
    ui.set_show_images(engine.show_images);
    ui.set_show_videos(engine.show_videos);
    ui.set_show_audio(engine.show_audio);
    ui.set_skip_existing(engine.skip_existing);
    ui.set_strip_metadata(engine.strip_metadata);
    ui.set_two_pass(engine.two_pass);
    ui.set_use_hw(engine.use_hw);
    ui.set_hw_accel(engine.hw_accel.as_str().into());
    ui.set_overall_progress((engine.overall_progress / 100.0).clamp(0.0, 1.0) as f32);
    ui.set_status_text(engine.status_text.as_str().into());
    ui.set_convert_button_text(engine.convert_button_text().into());

    let recent: Vec<String> = engine
        .log_lines
        .iter()
        .rev()
        .take(20)
        .rev()
        .cloned()
        .collect();
    ui.set_log_text(recent.join("\n").into());
}

/// The quality the engine will actually use: the preset's own value unless the user picked
/// Custom, so the number next to the slider never shows a stale custom value.
fn effective_quality(engine: &ConversionEngine) -> u8 {
    if engine.preset == Preset::Custom {
        engine.custom_quality
    } else {
        Preset::quality_from_preset(engine.preset)
    }
}

fn file_name(path: &str) -> String {
    PathBuf::from(path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}

fn format_size(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    format!("{:.1} {}", size, UNITS[unit])
}
