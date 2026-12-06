#![windows_subsystem = "windows"]

mod converter;
mod engine;
mod ffmpeg;
mod quick_convert;
mod slint_ui;
mod themes;

/// Explorer "Convert with File Converter" integration. Three root (`*`) menus
/// are filtered by source extension with AppliesTo, because some associations
/// (notably VLC's MP4 ProgID) do not inherit perceived-type verbs. The target
/// formats live in the machine-wide Explorer CommandStore: Windows does not
/// read custom SubCommands verbs from the per-user store. Both require the
/// installer's elevated token, so normal launches do not touch the registry.
#[cfg(not(debug_assertions))]
mod shell_menu {
    use crate::converter::{AUDIO_EXTS, IMAGE_EXTS, VIDEO_EXTS};
    use crate::engine::ALL_FORMATS;
    use std::os::windows::process::CommandExt;

    const NO_WINDOW: u32 = 0x08000000; // CREATE_NO_WINDOW
    const TITLE: &str = "Convert with File Converter";
    const CATEGORIES: [&str; 3] = ["image", "video", "audio"];
    const COMMAND_STORE: &str =
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\CommandStore\shell";

    fn query(key: &str, value: Option<&str>) -> String {
        let mut cmd = std::process::Command::new("reg");
        cmd.args(["query", key]);
        match value {
            Some(name) => {
                cmd.args(["/v", name]);
            }
            None => {
                cmd.arg("/ve");
            }
        }
        cmd.creation_flags(NO_WINDOW)
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).to_string())
            .unwrap_or_default()
    }

    fn value_is(key: &str, value: Option<&str>, expected: &str) -> bool {
        query(key, value).contains(expected)
    }

    fn set(key: &str, value: Option<&str>, data: &str) -> bool {
        let mut cmd = std::process::Command::new("reg");
        cmd.args(["add", key]);
        match value {
            Some(name) => {
                cmd.args(["/v", name]);
            }
            None => {
                cmd.arg("/ve");
            }
        }
        cmd.args(["/d", data, "/f"])
            .creation_flags(NO_WINDOW)
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false)
    }

    /// Writes only missing or stale values; callers may invoke it repeatedly.
    fn ensure(key: &str, value: Option<&str>, data: &str) -> bool {
        value_is(key, value, data) || set(key, value, data)
    }

    fn delete_key(key: &str) {
        let _ = std::process::Command::new("reg")
            .args(["delete", key, "/f"])
            .creation_flags(NO_WINDOW)
            .output();
    }

    fn category_title(category: &str) -> &'static str {
        match category {
            "image" => "Images",
            "video" => "Videos",
            "audio" => "Audio",
            _ => "Files",
        }
    }

    /// A single root-level menu per media category. The `*` class is used
    /// because many video associations (for example VLC's MP4 ProgID) do not
    /// inherit SystemFileAssociations verbs, while `*` verbs are always merged.
    /// AppliesTo keeps the three menus mutually exclusive by extension.
    fn parent_key(category: &str) -> String {
        format!(
            r"HKLM\Software\Classes\*\shell\File Converter {}",
            category_title(category)
        )
    }

    /// Previous builds registered the menu on the perceived-type classes.
    fn old_category_key(category: &str) -> String {
        format!(
            r"HKLM\Software\Classes\SystemFileAssociations\{category}\shell\File Converter"
        )
    }

    /// The converter treats these lists as the source of truth for input
    /// support; using them here keeps the Explorer filter in step with it.
    fn input_exts(category: &str) -> &'static [&'static str] {
        match category {
            "image" => IMAGE_EXTS,
            "video" => VIDEO_EXTS,
            "audio" => AUDIO_EXTS,
            _ => &[],
        }
    }

    fn applies_to(category: &str) -> String {
        input_exts(category)
            .iter()
            .map(|ext| format!("System.FileExtension:=.{ext}"))
            .collect::<Vec<_>>()
            .join(" OR ")
    }

    fn legacy_category_key(category: &str) -> String {
        format!(
            r"HKCU\Software\Classes\SystemFileAssociations\{category}\shell\File Converter"
        )
    }

    fn legacy_key(ext: &str) -> String {
        format!(r"HKCU\Software\Classes\.{ext}\shell\File Converter")
    }

    fn command_id(ext: &str) -> String {
        format!("FileConverter.{}", ext.to_ascii_uppercase())
    }

    fn command_key(ext: &str) -> String {
        format!(r"{COMMAND_STORE}\{}", command_id(ext))
    }

    fn command_line(exe_path: &str, ext: &str) -> String {
        format!("\"{exe_path}\" --convert {ext} \"%1\"")
    }

    fn target_formats(category: &str) -> Vec<&'static str> {
        ALL_FORMATS
            .iter()
            .filter(|(_, _, cat)| *cat == category)
            .map(|(ext, _, _)| *ext)
            .collect()
    }

    /// Older versions registered one verb per extension, and an earlier build
    /// registered the category menus per-user. Remove both so the machine-wide
    /// menu is not shadowed or shown twice.
    fn unregister_legacy() {
        for category in CATEGORIES {
            delete_key(&legacy_category_key(category));
        }
        for ext in IMAGE_EXTS
            .iter()
            .chain(VIDEO_EXTS)
            .chain(AUDIO_EXTS)
            .copied()
        {
            delete_key(&legacy_key(ext));
        }
    }

    fn register_commands(exe_path: &str) -> bool {
        let mut ok = true;
        for (ext, _, _) in ALL_FORMATS {
            let key = command_key(ext);
            let label = ext.to_ascii_uppercase();
            ok &= ensure(&key, Some("MUIVerb"), &label);
            ok &= ensure(&key, Some("Icon"), &format!("\"{exe_path}\",0"));
            ok &= ensure(&format!(r"{key}\command"), None, &command_line(exe_path, ext));
        }
        ok
    }

    fn register_categories(exe_path: &str) -> bool {
        let mut ok = true;
        for category in CATEGORIES {
            let key = parent_key(category);
            // Recreate rather than patch: old layouts may contain a default
            // value, a per-user shell subtree, or ExtendedSubCommandsKey, all
            // of which can suppress or override the SubCommands cascade.
            delete_key(&key);

            let ids: Vec<String> = target_formats(category)
                .into_iter()
                .map(command_id)
                .collect();
            ok &= ensure(&key, Some("MUIVerb"), TITLE);
            ok &= ensure(&key, Some("Icon"), &format!("\"{exe_path}\",0"));
            // Only offer the verb for one file at a time; %1 is a single path.
            ok &= ensure(&key, Some("MultiSelectModel"), "Single");
            // Keep the three root menus mutually exclusive by file extension.
            ok &= ensure(&key, Some("AppliesTo"), &applies_to(category));
            ok &= ensure(&key, Some("SubCommands"), &ids.join(";"));
        }
        ok
    }

    fn unregister_categories() {
        for category in CATEGORIES {
            delete_key(&parent_key(category));
            delete_key(&old_category_key(category));
        }
    }

    fn unregister_commands() {
        for (ext, _, _) in ALL_FORMATS {
            delete_key(&command_key(ext));
        }
    }

    fn notify_shell() {
        const SHCNE_ASSOCCHANGED: i32 = 0x08000000;
        const SHCNF_IDLIST: u32 = 0x0000;
        const SHCNF_FLUSH: u32 = 0x1000;

        #[link(name = "shell32")]
        unsafe extern "system" {
            fn SHChangeNotify(
                event: i32,
                flags: u32,
                item1: *const core::ffi::c_void,
                item2: *const core::ffi::c_void,
            );
        }

        unsafe {
            SHChangeNotify(
                SHCNE_ASSOCCHANGED,
                SHCNF_IDLIST | SHCNF_FLUSH,
                core::ptr::null(),
                core::ptr::null(),
            );
        }
    }

    /// Adds or repairs the menus. The installer calls this with an elevated
    /// token; returns false if the machine-wide CommandStore could not be
    /// written, in which case no empty menu is left behind.
    pub fn register() -> bool {
        let exe_path = match std::env::current_exe() {
            Ok(path) => path.to_string_lossy().to_string(),
            // Without a known executable path the entries would be broken commands.
            Err(_) => return false,
        };

        unregister_legacy();
        // Clear old and current menus before writing, so a failure midway
        // cannot leave a menu pointing at a partial set of commands.
        unregister_categories();

        if !register_commands(&exe_path) {
            unregister_commands();
            notify_shell();
            return false;
        }

        let categories_ok = register_categories(&exe_path);
        if !categories_ok {
            unregister_categories();
            // Keep registration all-or-nothing; otherwise a later run could
            // leave the successful commands with no visible menu.
            unregister_commands();
        }
        notify_shell();
        categories_ok
    }

    /// Used by the uninstaller so no dead menu entries remain.
    pub fn unregister() {
        unregister_categories();
        unregister_commands();
        unregister_legacy();
        notify_shell();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // Explorer's context menu runs `--convert <format> <file>` and exits without
    // ever creating the main window. Normal launches fall through below.
    if let Some(code) = quick_convert::run_from_args(&args) {
        std::process::exit(code);
    }

    #[cfg(not(debug_assertions))]
    {
        if args.iter().any(|arg| arg == "--unregister-shell") {
            shell_menu::unregister();
            return;
        }
        if args.iter().any(|arg| arg == "--register-shell") {
            std::process::exit(if shell_menu::register() { 0 } else { 1 });
        }
        // Registration writes HKLM and therefore needs the installer's
        // elevated token; a normal launch must not touch it.
    }
    #[cfg(debug_assertions)]
    let _ = &args;

    slint_ui::run();
}
