use crate::converter::{build_output_path, convert_file, file_category};
use crate::engine::{ALL_FORMATS, ConversionEngine};
use std::path::Path;
use std::sync::atomic::AtomicBool;

/// Handles the Explorer context-menu command:
/// `fileconverterrust.exe --convert <format> <file> [--quiet]`.
/// Returns `Some(exit_code)` when the command was handled; normal launches return `None`.
pub fn run_from_args(args: &[String]) -> Option<i32> {
    if args.first().map(String::as_str) != Some("--convert") {
        return None;
    }

    let quiet = args.iter().any(|arg| arg == "--quiet");
    let positional: Vec<&str> = args
        .iter()
        .skip(1)
        .filter(|arg| arg.as_str() != "--quiet")
        .map(String::as_str)
        .collect();

    if positional.len() != 2 {
        return Some(fail(
            quiet,
            "Usage: fileconverterrust.exe --convert <format> <file>",
        ));
    }

    Some(convert(positional[0], positional[1], quiet))
}

fn convert(target: &str, input: &str, quiet: bool) -> i32 {
    let target = target.trim_start_matches('.').to_lowercase();

    if !Path::new(input).is_file() {
        return fail(quiet, &format!("File not found:\n{input}"));
    }

    let input_category = file_category(input);
    if input_category == "unknown" {
        return fail(quiet, "That file type is not supported.");
    }

    let Some((_, _, target_category)) = ALL_FORMATS
        .iter()
        .find(|(ext, _, _)| *ext == target.as_str())
    else {
        return fail(quiet, "That output format is not supported.");
    };
    if *target_category != input_category {
        return fail(quiet, "That output format does not match this file type.");
    }

    let mut engine = ConversionEngine::new();
    engine.check_ffmpeg();
    let (Some(ffmpeg), Some(ffprobe)) = (engine.ffmpeg_path.clone(), engine.ffprobe_path.clone())
    else {
        return fail(
            quiet,
            "ffmpeg and ffprobe were not found.\nPut them next to File Converter.exe or on PATH.",
        );
    };

    // Context conversions stay beside the original, like an Explorer verb.
    // Existing outputs are never replaced: build_output_path adds (2), (3), ...
    let parent = Path::new(input)
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_string_lossy()
        .to_string();
    let mut taken = Vec::new();
    let output = loop {
        let candidate =
            build_output_path(&parent, &engine.output_name_pattern, input, &target, &taken);
        if !Path::new(&candidate).exists() {
            break candidate;
        }
        taken.push(candidate);
    };

    let cancel = AtomicBool::new(false);
    let result = convert_file(
        &ffmpeg,
        &ffprobe,
        input,
        &output,
        engine.preset,
        engine.custom_quality,
        engine.strip_metadata,
        engine.two_pass,
        engine.use_hw,
        &engine.hw_accel,
        &cancel,
        &mut |_, _| {},
    );

    match result {
        Ok(()) => {
            if !quiet {
                show(
                    "Conversion complete",
                    &format!("Saved:\n{output}"),
                    rfd::MessageLevel::Info,
                );
            }
            0
        }
        Err(err) => fail(quiet, &format!("Could not convert the file:\n{err}")),
    }
}

fn fail(quiet: bool, message: &str) -> i32 {
    // Harmless in Explorer (no console), and useful when the verb is tested
    // from a terminal with --quiet.
    eprintln!("{message}");
    if !quiet {
        show("Conversion failed", message, rfd::MessageLevel::Error);
    }
    1
}

fn show(title: &str, message: &str, level: rfd::MessageLevel) {
    let _ = rfd::MessageDialog::new()
        .set_level(level)
        .set_buttons(rfd::MessageButtons::Ok)
        .set_title(title)
        .set_description(message)
        .show();
}
