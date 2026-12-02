#![windows_subsystem = "windows"]

mod app;
mod converter;
mod engine;
mod ffmpeg;

use app::{ALL_FORMATS, FileConverterApp};
use std::os::windows::process::CommandExt;
use eframe::egui;

fn register_context_menu() {
    let exe_path = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("fileconverterrust.exe").to_string_lossy().to_string()))
        .unwrap_or_default();
    for (ext, _, _) in ALL_FORMATS {
        let cmd_key = format!(r"HKCU\Software\Classes\.{ext}\shell\File Converter\command");
        let cmd_args = vec![
            "add".to_string(),
            cmd_key.clone(),
            "/ve".to_string(),
            "/d".to_string(),
            format!("\"{}\" \"%1\"", exe_path),
            "/f".to_string(),
        ];
        let _ = std::process::Command::new("reg")
            .creation_flags(0x08000000) // CREATE_NO_WINDOW
            .args(cmd_args)
            .output();
        let title_key = format!(r"HKCU\Software\Classes\.{ext}\shell\File Converter");
        let title_args = vec![
            "add".to_string(),
            title_key.clone(),
            "/ve".to_string(),
            "Convert with File Converter".to_string(),
            "/f".to_string(),
        ];
        let _ = std::process::Command::new("reg")
            .creation_flags(0x08000000) // CREATE_NO_WINDOW
            .args(title_args)
            .output();
    }
}

fn main() -> eframe::Result {
    register_context_menu();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([700.0, 650.0])
            .with_min_inner_size([600.0, 500.0])
            .with_title("File Converter")
            .with_resizable(true)
            .with_maximized(false)
            .with_max_inner_size([1200.0, 900.0]),
        ..Default::default()
    };
    eframe::run_native(
        "File Converter",
        options,
        Box::new(|_cc| Ok(Box::new(FileConverterApp::new()))),
    )
}
