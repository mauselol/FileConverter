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
            .with_title("File Converter"),
        ..Default::default()
    };
    eframe::run_native(
        "File Converter",
        options,
        Box::new(|_cc| Ok(Box::new(FileConverterApp::new()))),
    )
}
