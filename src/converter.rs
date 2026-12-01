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

impl Preset {
    /// Target video bitrate in kbps (used for -b:v).
    pub fn bitrate_kbps(&self) -> u32 {
        match self {
            Preset::Small => 800,
            Preset::Medium => 2500,
            Preset::High => 5000,
            Preset::Max => 9999,
            Preset::Custom => 2500,
        }
    }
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

/// Returns whether the given lowercase extension (without dot) can be used as a conversion target.
pub fn is_supported_output(ext: &str) -> bool {
    IMAGE_EXTS.contains(&ext)
        || AUDIO_EXTS.contains(&ext)
        || VIDEO_EXTS.contains(&ext)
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
/// When `two_pass` is set, uses two-pass encoding with the given `pass` (1 or 2).
pub fn build_args(input_file: &str, output_file: &str, preset: Preset, custom_quality: u8, strip_metadata: bool, two_pass: bool, pass: i32, use_hw: bool, hw_accel: &str) -> Vec<String> {
    let mut args = Vec::new();
    args.push("-y".to_string()); // overwrite output
    args.push("-i".to_string());
    args.push(input_file.to_string());

    if strip_metadata {
        args.push("-map_metadata".to_string());
        args.push("-1".to_string());
    }

    let out_ext = ext_of(output_file);

    if IMAGE_EXTS.contains(&out_ext.as_str()) {
        build_image_args(&mut args, &out_ext, preset, custom_quality);
    } else if AUDIO_EXTS.contains(&out_ext.as_str()) {
        build_audio_args(&mut args, &out_ext, preset, custom_quality);
    } else {
        build_video_args(&mut args, &out_ext, preset, custom_quality, use_hw, hw_accel);
    }

    let out = if two_pass && pass == 1 { "-".to_string() } else { output_file.to_string() };
    if two_pass && pass == 1 {
        args.push("-f".to_string());
        args.push("null".to_string());
    }
    if two_pass {
        args.push("-pass".to_string());
        args.push(pass.to_string());
    }
    args.push(out);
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
    // Only map video (cover art) for containers that support it (e.g. m4a).
    // Pure audio formats like flac/mp3/wav/ogg don't support video streams.
    if ext == "m4a" {
        args.push("-map".to_string());
        args.push("0:v?".to_string());
        args.push("-c:v".to_string());
        args.push("copy".to_string());
    }
    args.push("-map_metadata".to_string());
    args.push("0".to_string());
    let codec = match ext {
        "mp3" => "libmp3lame",
        "aac" | "m4a" => "aac",
        "flac" => "flac",
        "ogg" => "libvorbis",
        "opus" => "libopus",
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

fn build_video_args(args: &mut Vec<String>, ext: &str, preset: Preset, custom_quality: u8, use_hw: bool, hw_accel: &str) {
    let (video_codec, audio_codec, container_args) = match ext {
        "mp4" | "mov" => ("libx264", "aac", vec!["-movflags".to_string(), "+faststart".to_string()]),
        "mkv" => ("libx265", "opus", vec![]),
        "webm" => ("libvpx-vp9", "opus", vec![]),
        "avi" => ("mpeg4", "mp3", vec![]),
        _ => ("libx264", "aac", vec![]),
    };

    if use_hw {
        args.push("-hwaccel".to_string());
        args.push(hw_accel.to_string());
    }

    args.push("-c:v".to_string());
    args.push(video_codec.to_string());
    args.push("-crf".to_string());
    let crf = match preset {
        Preset::Custom => Preset::crf_from_quality(custom_quality),
        _ => preset.crf(),
    };
    args.push(crf.to_string());
    args.push("-b:v".to_string());
    args.push((preset.bitrate_kbps() * 1000).to_string());
    args.push("-preset".to_string());
    args.push(preset.preset_speed().to_string());
    args.push("-c:a".to_string());
    args.push(audio_codec.to_string());
    args.push("-b:a".to_string());
    args.push((preset.bitrate_kbps() * 1000).to_string());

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
    strip_metadata: bool,
    two_pass: bool,
    use_hw: bool,
    hw_accel: &str,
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

    let result = if two_pass {
        let args1 = build_args(input_file, output_file, preset, custom_quality, strip_metadata, true, 1, use_hw, hw_accel);
        let args2 = build_args(input_file, output_file, preset, custom_quality, strip_metadata, true, 2, use_hw, hw_accel);
        let r1 = crate::ffmpeg::run_ffmpeg_with_progress(
            ffmpeg_path,
            &args1.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            total_duration,
            cancel_flag,
            &mut *on_progress,
        );
        if r1.is_err() { return r1; }
        crate::ffmpeg::run_ffmpeg_with_progress(
            ffmpeg_path,
            &args2.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            total_duration,
            cancel_flag,
            &mut *on_progress,
        )
    } else {
        let args = build_args(input_file, output_file, preset, custom_quality, strip_metadata, false, 2, use_hw, hw_accel);
        crate::ffmpeg::run_ffmpeg_with_progress(
            ffmpeg_path,
            &args.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            total_duration,
            cancel_flag,
            on_progress,
        )
    };
    result
}

// (validate_paths removed as unused)
