#![windows_subsystem = "windows"]

mod app;
mod converter;
mod ffmpeg;

use app::FileConverterApp;
use eframe::egui;

fn main() -> eframe::Result {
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
