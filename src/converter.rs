use std::path::Path;
use std::fs;
use std::sync::atomic::AtomicBool;

/// Quality presets for conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Preset {
    Small,
    Medium,
    High,
    Max,
    Custom,
}

impl Default for Preset {
    fn default() -> Self {
        Preset::Medium
    }
}

impl Preset {
    #[allow(dead_code)]
    pub fn label(&self) -> &'static str {
        match self {
            Preset::Small => "Small",
            Preset::Medium => "Medium",
            Preset::High => "High",
            Preset::Max => "Max",
            Preset::Custom => "Custom",
        }
    }

    pub fn crf(&self) -> i32 {
        match self {
            Preset::Small => 28,
            Preset::Medium => 23,
            Preset::High => 18,
            Preset::Max => 0,
            Preset::Custom => 23, // overridden by custom_quality at call site
        }
    }

    pub fn preset_speed(&self) -> &'static str {
        match self {
            Preset::Small => "fast",
            Preset::Medium => "medium",
            Preset::High => "slow",
            Preset::Max => "slower",
            Preset::Custom => "medium",
        }
    }

    /// Map a 0-100 quality slider value to a CRF value (lower = better quality).
    pub fn crf_from_quality(quality: u8) -> i32 {
        51 - ((quality as u32 * 51 / 100) as i32).clamp(0, 51)
    }

    /// Map a 0-100 quality slider value to an audio q:a value (0-10).
    pub fn audio_q_from_quality(quality: u8) -> u8 {
        ((quality as u32 * 10 / 100) as u8).clamp(0, 10)
    }

    /// Equivalent 0-100 quality slider value for each preset.
    pub fn quality_from_preset(preset: Preset) -> u8 {
        match preset {
            Preset::Small => 45,
            Preset::Medium => 55,
            Preset::High => 70,
            Preset::Max => 100,
            Preset::Custom => 50,
        }
    }
}

/// Image extensions recognized by the converter.
const IMAGE_EXTS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "bmp", "tiff", "tif", "gif", "ico", "heic", "avif",
];

/// Video extensions recognized by the converter.
const VIDEO_EXTS: &[&str] = &[
    "mp4", "mkv", "webm", "avi", "mov", "wmv", "flv", "m4v", "mpeg", "mpg", "ts", "m2ts",
];

/// Audio-only extensions recognized by the converter.
const AUDIO_EXTS: &[&str] = &[
    "mp3", "wav", "flac", "ogg", "aac", "m4a", "wma",
];

/// Returns the lowercase file extension (without the leading dot).
fn ext_of(path: &str) -> String {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase()
}

/// Returns the category of a file: "image", "video", "audio", or "unknown".
pub fn file_category(path: &str) -> &'static str {
    let ext = ext_of(path);
    if IMAGE_EXTS.contains(&ext.as_str()) {
        "image"
    } else if VIDEO_EXTS.contains(&ext.as_str()) {
        "video"
    } else if AUDIO_EXTS.contains(&ext.as_str()) {
        "audio"
    } else {
        "unknown"
    }
}

/// Suggests an output path by replacing the input extension with the target extension.
#[allow(dead_code)]
pub fn suggest_output_path(input_file: &str, target_ext: &str) -> String {
    let ext = if target_ext.starts_with('.') {
        target_ext.to_string()
    } else {
        format!(".{}", target_ext)
    };
    let path = Path::new(input_file);
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let parent = path.parent().unwrap_or_else(|| Path::new(""));
    parent.join(format!("{}{}", stem, ext)).to_string_lossy().to_string()
}

/// Ensures the output file's parent directory exists. Returns false on failure.
pub fn ensure_output_dir(output_file: &str) -> bool {
    if let Some(parent) = Path::new(output_file).parent() {
        if !parent.as_os_str().is_empty() {
            return fs::create_dir_all(parent).is_ok();
        }
    }
    true
}

/// Builds ffmpeg arguments for converting a file.
/// `custom_quality` is a 0-100 slider value, used only when `preset` is `Preset::Custom`.
pub fn build_args(input_file: &str, output_file: &str, preset: Preset, custom_quality: u8) -> Vec<String> {
    let mut args = Vec::new();
    args.push("-y".to_string()); // overwrite output
    args.push("-i".to_string());
    args.push(input_file.to_string());

    let out_ext = ext_of(output_file);

    if IMAGE_EXTS.contains(&out_ext.as_str()) {
        build_image_args(&mut args, &out_ext, preset, custom_quality);
    } else if AUDIO_EXTS.contains(&out_ext.as_str()) {
        build_audio_args(&mut args, &out_ext, preset, custom_quality);
    } else {
        build_video_args(&mut args, &out_ext, preset, custom_quality);
    }

    args.push(output_file.to_string());
    args
}

fn build_image_args(args: &mut Vec<String>, ext: &str, preset: Preset, custom_quality: u8) {
    if ext == "png" {
        let level = match preset {
            Preset::Custom => {
                // PNG compression level 0-9, inverted from quality slider
                9 - (custom_quality as u32 * 9 / 100).clamp(0, 9) as u8
            }
            _ => 6,
        };
        args.push("-compression_level".to_string());
        args.push(level.to_string());
    } else {
        let q = match preset {
            Preset::Small => 31,
            Preset::Medium => 15,
            Preset::High => 5,
            Preset::Max => 1,
            Preset::Custom => custom_quality.clamp(1, 31),
        };
        args.push("-q:v".to_string());
        args.push(q.to_string());
    }
}

fn build_audio_args(args: &mut Vec<String>, ext: &str, preset: Preset, custom_quality: u8) {
    // Audio-only: map audio + optional cover art, preserve metadata
    args.push("-map".to_string());
    args.push("0:a".to_string());
    args.push("-map".to_string());
    args.push("0:v?".to_string());
    args.push("-map_metadata".to_string());
    args.push("0".to_string());
    // Only copy video (cover art) for containers that support it (e.g. m4a).
    // Pure audio formats like flac/mp3/wav/ogg don't support video streams.
    if ext == "m4a" {
        args.push("-c:v".to_string());
        args.push("copy".to_string());
    }
    let codec = match ext {
        "mp3" => "libmp3lame",
        "aac" | "m4a" => "aac",
        "flac" => "flac",
        "ogg" => "libvorbis",
        "wma" => "wmav2",
        "wav" => "pcm_s16le",
        _ => "copy",
    };
    args.push("-c:a".to_string());
    args.push(codec.to_string());
    // Audio quality via -q:a for codecs that support it
    if codec != "copy" && codec != "flac" && codec != "pcm_s16le" {
        let q = match preset {
            Preset::Small => 4,
            Preset::Medium => 6,
            Preset::High => 8,
            Preset::Max => 9,
            Preset::Custom => Preset::audio_q_from_quality(custom_quality),
        };
        args.push("-q:a".to_string());
        args.push(q.to_string());
    }
}

fn build_video_args(args: &mut Vec<String>, ext: &str, preset: Preset, custom_quality: u8) {
    let (video_codec, audio_codec, container_args) = match ext {
        "mp4" | "mov" => ("libx264", "aac", vec!["-movflags".to_string(), "+faststart".to_string()]),
        "mkv" => ("libx265", "opus", vec![]),
        "webm" => ("libvpx-vp9", "opus", vec![]),
        "avi" => ("mpeg4", "mp3", vec![]),
        _ => ("libx264", "aac", vec![]),
    };

    args.push("-c:v".to_string());
    args.push(video_codec.to_string());
    args.push("-crf".to_string());
    let crf = match preset {
        Preset::Custom => Preset::crf_from_quality(custom_quality),
        _ => preset.crf(),
    };
    args.push(crf.to_string());
    args.push("-preset".to_string());
    args.push(preset.preset_speed().to_string());
    args.push("-c:a".to_string());
    args.push(audio_codec.to_string());

    for a in container_args {
        args.push(a);
    }
}

/// Converts a single file, reporting progress via callbacks.
/// Returns `Ok(())` on success, or `Err(String)` with a human-readable error.
pub fn convert_file(
    ffmpeg_path: &str,
    ffprobe_path: &str,
    input_file: &str,
    output_file: &str,
    preset: Preset,
    custom_quality: u8,
    cancel_flag: &AtomicBool,
    on_progress: &mut dyn FnMut(f64, &str),
) -> Result<(), String> {
    // Validate input exists
    if !Path::new(input_file).exists() {
        return Err(format!("Input file not found: {}", input_file));
    }

    // Probe duration for all recognized media types to enable progress reporting
    let total_duration = match file_category(input_file) {
        "video" | "audio" | "image" => crate::ffmpeg::get_duration(ffprobe_path, input_file),
        _ => None,
    };

    // Ensure output directory exists
    if !ensure_output_dir(output_file) {
        return Err(format!("Could not create output directory for: {}", output_file));
    }

    let args = build_args(input_file, output_file, preset, custom_quality);
    crate::ffmpeg::run_ffmpeg_with_progress(
        ffmpeg_path,
        &args.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
        total_duration,
        cancel_flag,
        on_progress,
    )
}

/// Validates that input and output are not the same file, and input exists.
#[allow(dead_code)]
pub fn validate_paths(input_file: &str, output_file: &str) -> Result<(), String> {
    let input_path = Path::new(input_file);
    let output_path = Path::new(output_file);

    if input_file.is_empty() {
        return Err("Please select an input file".to_string());
    }

    if !input_path.exists() {
        return Err(format!("Input file not found: {}", input_file));
    }

    if output_file.is_empty() {
        return Err("Please specify an output file".to_string());
    }

    // Canonicalize both paths and compare (handles symlinks, relative paths, etc.)
    match (input_path.canonicalize(), output_path.canonicalize()) {
        (Ok(in_can), Ok(out_can)) => {
            if in_can == out_can {
                return Err("Input and output files must be different".to_string());
            }
        }
        (Ok(in_can), Err(_)) => {
            // Output doesn't exist yet. Resolve output against the current directory
            // so relative paths are compared correctly against the canonical input.
            let out_abs = if output_path.is_absolute() {
                output_path.to_path_buf()
            } else {
                std::env::current_dir()
                    .unwrap_or_default()
                    .join(output_path)
            };
            let out_norm = out_abs.to_string_lossy().to_lowercase();
            let in_norm = in_can.to_string_lossy().to_lowercase();
            if in_norm == out_norm {
                return Err("Input and output files must be different".to_string());
            }
        }
        (Err(_), Ok(out_can)) => {
            // Input doesn't exist (already checked above), but guard anyway.
            let _ = out_can;
        }
        _ => {
            // Both paths failed to canonicalize; skip same-file check.
        }
    }

    Ok(())
}
