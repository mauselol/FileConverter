#![windows_subsystem = "windows"]

mod converter;
mod engine;
mod ffmpeg;
mod slint_ui;

/// Explorer "Convert with File Converter" integration. Debug builds skip it so `cargo run`
/// cannot repoint the installed menu at a target folder that `cargo clean` removes.
#[cfg(not(debug_assertions))]
mod shell_menu {
    use crate::engine::ALL_FORMATS;
    use std::os::windows::process::CommandExt;

    const NO_WINDOW: u32 = 0x08000000; // CREATE_NO_WINDOW
    const TITLE: &str = "Convert with File Converter";

    /// True when `key`'s default value already holds `expected`.
    fn value_is(key: &str, expected: &str) -> bool {
        std::process::Command::new("reg")
            .args(["query", key, "/ve"])
            .creation_flags(NO_WINDOW)
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).contains(expected))
            .unwrap_or(false)
    }

    fn set_value(key: &str, data: &str) {
        let _ = std::process::Command::new("reg")
            .args(["add", key, "/ve", "/d", data, "/f"])
            .creation_flags(NO_WINDOW)
            .output();
    }

    /// Adds or repairs the verb for every supported extension, writing only what is missing
    /// or stale. Runs on a background thread, so a healthy registry costs read-only probes
    /// and no writes, and a partial registration from an interrupted run is repaired.
    pub fn register() {
        let exe_path = match std::env::current_exe() {
            Ok(path) => path.to_string_lossy().to_string(),
            // Without a known executable path the entries would be broken commands.
            Err(_) => return,
        };
        let command = format!(r#""{exe_path}" "%1""#);
        for (ext, _, _) in ALL_FORMATS {
            let title_key = format!(r"HKCU\Software\Classes\.{ext}\shell\File Converter");
            if !value_is(&title_key, TITLE) {
                set_value(&title_key, TITLE);
            }
            let command_key = format!(r"{title_key}\command");
            if !value_is(&command_key, &command) {
                set_value(&command_key, &command);
            }
        }
    }
}

fn main() {
    // Never delay the window on registry work: the first run writes 19 extensions with two
    // reg.exe calls each, which used to take over two seconds before the window appeared.
    #[cfg(not(debug_assertions))]
    std::thread::spawn(shell_menu::register);
    slint_ui::run();
}
