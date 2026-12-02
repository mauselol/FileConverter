mod engine;

use engine::{ConversionEngine, EngineMsg, Preset};
use slint::{Model, ModelRc, VecModel, Weak};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::thread;

slint::include_modules!();

fn main() {
    let ui = MainWindow::new().unwrap();
    
    // Create the engine
    let engine = Rc::new(std::cell::RefCell::new(ConversionEngine::new()));
    engine.borrow_mut().check_ffmpeg();
    
    // Set up the UI callbacks
    setup_callbacks(&ui, engine.clone());
    
    // Start the event loop for message handling
    let ui_weak = ui.as_weak();
    let engine_clone = engine.clone();
    slint::Timer::default().start(slint::TimerMode::Repeated, std::time::Duration::from_millis(50), move || {
        let mut engine = engine_clone.borrow_mut();
        engine.handle_messages();        
        // Update UI with engine state
        if let Some(ui) = ui_weak.upgrade() {
            update_ui_from_engine(&ui, &engine);
        }
    });
    
    ui.run().unwrap();
}

fn setup_callbacks(ui: &MainWindow, engine: Rc<std::cell::RefCell<ConversionEngine>>) {
    // Add files callback
    let engine_clone = engine.clone();
    let ui_weak = ui.as_weak();
    ui.on_add_files(move || {
        if let Some(ui) = ui_weak.upgrade() {
            let dialog = rfd::FileDialog::new()                .add_filter("Supported files", &[                    "jpg", "jpeg", "png", "webp", "bmp", "tiff", "tif", "gif", "ico", "heic", "avif",                    "mp4", "mkv", "webm", "avi", "mov", "wmv", "flv", "m4v", "mpeg", "mpg", "ts", "m2ts",                    "mp3", "wav", "flac", "ogg", "aac", "m4a", "opus", "wma",                ])                .add_filter("All files", &["*"])                .pick_files();            
            if let Some(paths) = dialog {
                let mut engine = engine_clone.borrow_mut();
                for path in paths {
                    engine.add_file(path.to_string_lossy().to_string());
                }
                update_file_list(&ui, &engine);
            }
        }
    });
    
    // Add folder callback
    let engine_clone = engine.clone();
    let ui_weak = ui.as_weak();
    ui.on_add_folder(move || {
        if let Some(ui) = ui_weak.upgrade() {
            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                let mut engine = engine_clone.borrow_mut();
                engine.add_folder(&path.to_string_lossy());
                update_file_list(&ui, &engine);
            }
        }
    });
    
    // Remove file callback
    let engine_clone = engine.clone();
    let ui_weak = ui.as_weak();
    ui.on_remove_file(move |index: i32| {
        if let Some(ui) = ui_weak.upgrade() {
            let mut engine = engine_clone.borrow_mut();
            engine.remove_file(index as usize);
            update_file_list(&ui, &engine);
        }
    });
    
    // Clear files callback
    let engine_clone = engine.clone();
    let ui_weak = ui.as_weak();
    ui.on_clear_files(move || {
        if let Some(ui) = ui_weak.upgrade() {
            let mut engine = engine_clone.borrow_mut();
            engine.clear_files();
            update_file_list(&ui, &engine);
        }
    });
    
    // Browse output directory callback
    let engine_clone = engine.clone();
    let ui_weak = ui.as_weak();
    ui.on_browse_output(move || {
        if let Some(ui) = ui_weak.upgrade() {
            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                let mut engine = engine_clone.borrow_mut();
                engine.set_output_dir(path.to_string_lossy().to_string());
                ui.set_output_dir(engine.output_dir.clone().into());
            }
        }
    });
    
    // Change file format callback
    let engine_clone = engine.clone();
    let ui_weak = ui.as_weak();
    ui.on_change_file_format(move |index: i32, format: slint::SharedString| {
        if let Some(ui) = ui_weak.upgrade() {
            let mut engine = engine_clone.borrow_mut();
            if index >= 0 && (index as usize) < engine.input_paths.len() {
                let path = engine.input_paths[index as usize].clone();
                engine.set_file_format(&path, format.to_string());
            }
        }
    });
    
    // Apply format to all callback
    let engine_clone = engine.clone();
    let ui_weak = ui.as_weak();
    ui.on_apply_format_to_all(move || {
        if let Some(ui) = ui_weak.upgrade() {
            let mut engine = engine_clone.borrow_mut();
            engine.apply_format_to_all();
            update_file_list(&ui, &engine);
        }
    });
    
    // Set global target format callback
    let engine_clone = engine.clone();
    let ui_weak = ui.as_weak();
    ui.on_set_target_format(move |format: slint::SharedString| {
        if let Some(ui) = ui_weak.upgrade() {
            let mut engine = engine_clone.borrow_mut();
            engine.target_format = format.to_string();
            engine.apply_format_to_all();
            update_file_list(&ui, &engine);
        }
    });
    
    // Set preset callback
    let engine_clone = engine.clone();
    let ui_weak = ui.as_weak();
    ui.on_set_preset(move |preset_name: slint::SharedString| {
        if let Some(ui) = ui_weak.upgrade() {
            let mut engine = engine_clone.borrow_mut();
            let preset = match preset_name.as_str() {
                "Small" => Preset::Small,
                "Medium" => Preset::Medium,
                "High" => Preset::High,
                "Max" => Preset::Max,
                "Custom" => Preset::Custom,
                _ => Preset::Medium,            };
            engine.set_preset(preset);
            ui.set_custom_quality(engine.custom_quality as i32);
            ui.set_preset_buttons(preset_name);
        }
    });
    
    // Set custom quality callback
    let engine_clone = engine.clone();
    let ui_weak = ui.as_weak();
    ui.on_set_custom_quality(move |quality: i32| {
        if let Some(ui) = ui_weak.upgrade() {
            let mut engine = engine_clone.borrow_mut();
            engine.set_custom_quality(quality as u8);
        }
    });
    
    // Start conversion callback
    let engine_clone = engine.clone();
    let ui_weak = ui.as_weak();
    ui.on_start_conversion(move || {
        if let Some(ui) = ui_weak.upgrade() {
            let mut engine = engine_clone.borrow_mut();
            engine.start_conversion();
            ui.set_is_converting(engine.is_converting);
            ui.set_convert_button_text(if engine.batch_total > 1 {
                format!("Convert All ({} files)", engine.batch_total).into()            } else {
                "Convert File".into()            });
        }
    });
    
    // Cancel conversion callback
    let engine_clone = engine.clone();
    let ui_weak = ui.as_weak();
    ui.on_cancel_conversion(move || {
        if let Some(ui) = ui_weak.upgrade() {
            let mut engine = engine_clone.borrow_mut();
            engine.cancel_conversion();
            ui.set_is_converting(engine.is_converting);
        }
    });
    
    // Toggle category callbacks
    let engine_clone = engine.clone();
    let ui_weak = ui.as_weak();
    ui.on_toggle_show_images(move |checked: bool| {
        if let Some(ui) = ui_weak.upgrade() {
            let mut engine = engine_clone.borrow_mut();
            engine.show_images = checked;
            engine.mark_dirty();
            update_format_dropdowns(&ui, &engine);
        }
    });
    
    let engine_clone = engine.clone();
    let ui_weak = ui.as_weak();
    ui.on_toggle_show_videos(move |checked: bool| {
        if let Some(ui) = ui_weak.upgrade() {
            let mut engine = engine_clone.borrow_mut();
            engine.show_videos = checked;
            engine.mark_dirty();
            update_format_dropdowns(&ui, &engine);
        }
    });
    
    let engine_clone = engine.clone();
    let ui_weak = ui.as_weak();
    ui.on_toggle_show_audio(move |checked: bool| {
        if let Some(ui) = ui_weak.upgrade() {
            let mut engine = engine_clone.borrow_mut();
            engine.show_audio = checked;
            engine.mark_dirty();
            update_format_dropdowns(&ui, &engine);
        }
    });
    
    // Initial UI update
    update_ui_from_engine(&ui, &engine.borrow());
}

fn update_ui_from_engine(ui: &MainWindow, engine: &ConversionEngine) {
    // Update file list
    update_file_list(ui, engine);    
    // Update format dropdowns
    update_format_dropdowns(ui, engine);    
    // Update settings
    ui.set_output_dir(engine.output_dir.clone().into());
    ui.set_output_name_pattern(engine.output_name_pattern.clone().into());
    ui.set_target_format(engine.target_format.clone().into());
    ui.set_custom_quality(engine.custom_quality as i32);    
    let preset_name = match engine.preset {
        Preset::Small => "Small",
        Preset::Medium => "Medium",
        Preset::High => "High",
        Preset::Max => "Max",
        Preset::Custom => "Custom",    };
    ui.set_preset_buttons(preset_name.into());    
    ui.set_show_images(engine.show_images);
    ui.set_show_videos(engine.show_videos);
    ui.set_show_audio(engine.show_audio);
    ui.set_skip_existing(engine.skip_existing);
    ui.set_strip_metadata(engine.strip_metadata);
    ui.set_two_pass(engine.two_pass);
    ui.set_use_hw(engine.use_hw);
    ui.set_hw_accel(engine.hw_accel.clone().into());    
    // Update ffmpeg status
    ui.set_ffmpeg_ready(engine.is_ffmpeg_ready());    
    // Update conversion state
    ui.set_is_converting(engine.is_converting);
    ui.set_cancelling(engine.cancelling);
    ui.set_overwrite_pending(engine.overwrite_pending);    
    if engine.overwrite_pending {
        ui.set_convert_button_text("Overwrite Confirm".into());
    } else if engine.batch_total > 1 {
        ui.set_convert_button_text(format!("Convert All ({} files)", engine.batch_total).into());
    } else {
        ui.set_convert_button_text("Convert File".into());
    }    
    // Update progress
    if engine.is_converting && engine.batch_total > 0 {
        let overall = if engine.batch_index > 0 {
            (engine.batch_index as f64 / engine.batch_total as f64) * 100.0
        } else {
            0.0
        };
        ui.set_overall_progress(overall as f32);
        ui.set_status_text(format!("File {} of {}", engine.batch_index + 1, engine.batch_total).into());
    } else {
        ui.set_overall_progress(0.0);
        ui.set_status_text("Ready".into());
    }
}

fn update_file_list(ui: &MainWindow, engine: &ConversionEngine) {
    let file_data: Vec<FileItem> = engine.input_paths.iter().enumerate().map(|(i, path)| {
        let name = PathBuf::from(path).file_name().unwrap_or_default().to_string_lossy().to_string();
        let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        let format = engine.get_file_format(i);
        let format_label = engine::format_label(&format);
        let formats = engine.get_formats_for_file(i);
        let format_options: Vec<FormatOption> = formats.iter().map(|(ext, label)| {
            FormatOption {
                ext: (*ext).into(),
                label: (*label).into(),
            }        }).collect();        
        FileItem {
            index: i as i32,
            name: name.into(),
            size: format_size(size),
            format: format.into(),
            format_label: format_label.into(),
            format_options: ModelRc::new(VecModel::from(format_options)),
            progress: 0.0,
            status: "Waiting".into(),
        }    }).collect();    
    ui.set_file_list(ModelRc::new(VecModel::from(file_data)));
}

fn update_format_dropdowns(ui: &MainWindow, engine: &ConversionEngine) {
    // Update global format dropdown
    let formats = engine.filtered_formats();
    let global_options: Vec<FormatOption> = formats.iter().map(|(ext, label)| {
        FormatOption {
            ext: (*ext).into(),
            label: (*label).into(),
        }    }).collect();
    ui.set_global_format_options(ModelRc::new(VecModel::from(global_options)));    
    // Per-file format options are updated via update_file_list
}

fn format_size(bytes: u64) -> slint::SharedString {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;    }    format!("{:.1} {}", size, UNITS[unit]).into()
}