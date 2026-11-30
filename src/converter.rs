use std::path::Path;
use std::fs;
use std::sync::atomic::AtomicBool;

/// Quality presets for conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Preset {
    Small,
    Medium,
    High,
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
        }
    }

    pub fn crf(&self) -> i32 {
        match self {
            Preset::Small => 28,
            Preset::Medium => 23,
            Preset::High => 18,
        }
    }

    pub fn preset_speed(&self) -> &'static str {
        match self {
            Preset::Small => "fast",
            Preset::Medium => "medium",
            Preset::High => "slow",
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

/// Returns the suggested target formats for a given file type.
pub fn suggested_formats(path: &str) -> Vec<(&'static str, &'static str)> {
    let ext = ext_of(path);
    if IMAGE_EXTS.contains(&ext.as_str()) {
        vec![
            ("png", "PNG Image"),
            ("jpg", "JPEG Image"),
            ("webp", "WEBP Image"),
            ("bmp", "BMP Image"),
        ]
    } else if VIDEO_EXTS.contains(&ext.as_str()) {
        vec![
            ("mp4", "MP4 Video"),
            ("mkv", "Matroska Video"),
            ("webm", "WebM Video"),
            ("avi", "AVI Video"),
            ("mov", "QuickTime Video"),
        ]
    } else if AUDIO_EXTS.contains(&ext.as_str()) {
        vec![
            ("mp3", "MP3 Audio"),
            ("wav", "WAV Audio"),
            ("flac", "FLAC Audio"),
            ("ogg", "OGG Audio"),
        ]
    } else {
        vec![]
    }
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
pub fn build_args(input_file: &str, output_file: &str, preset: Preset) -> Vec<String> {
    let mut args = Vec::new();
    args.push("-y".to_string()); // overwrite output
    args.push("-i".to_string());
    args.push(input_file.to_string());

    let out_ext = ext_of(output_file);

    if IMAGE_EXTS.contains(&out_ext.as_str()) {
        build_image_args(&mut args, &out_ext, preset);
    } else if AUDIO_EXTS.contains(&out_ext.as_str()) {
        build_audio_args(&mut args, &out_ext, preset);
    } else {
        build_video_args(&mut args, &out_ext, preset);
    }

    args.push(output_file.to_string());
    args
}

fn build_image_args(args: &mut Vec<String>, ext: &str, preset: Preset) {
    if ext == "png" {
        args.push("-compression_level".to_string());
        args.push("6".to_string());
    } else {
        let q = match preset {
            Preset::Small => 9,
            Preset::Medium => 5,
            Preset::High => 2,
        };
        args.push("-q:v".to_string());
        args.push(q.to_string());
    }
}

fn build_audio_args(args: &mut Vec<String>, _ext: &str, preset: Preset) {
    // Audio-only: no video codec, just re-encode audio
    args.push("-vn".to_string());
    let codec = match _ext {
        "mp3" => "libmp3lame",
        "aac" | "m4a" => "aac",
        "flac" => "flac",
        "ogg" => "libvorbis",
        "wma" => "wmav2",
        _ => "copy",
    };
    args.push("-c:a".to_string());
    args.push(codec.to_string());
    // Audio quality via -q:a for codecs that support it
    if codec != "copy" && codec != "flac" {
        let q = match preset {
            Preset::Small => 4,
            Preset::Medium => 6,
            Preset::High => 8,
        };
        args.push("-q:a".to_string());
        args.push(q.to_string());
    }
}

fn build_video_args(args: &mut Vec<String>, ext: &str, preset: Preset) {
    let (video_codec, audio_codec, container_args) = match ext {
        "mp4" => ("libx264", "aac", vec!["-movflags".to_string(), "+faststart".to_string()]),
        "mkv" | "webm" => ("libx265", "opus", vec![]),
        "avi" => ("mpeg4", "mp3", vec![]),
        "mov" => ("prores_ks", "pcm_s16le", vec![]),
        _ => ("libx264", "aac", vec![]),
    };

    args.push("-c:v".to_string());
    args.push(video_codec.to_string());
    args.push("-crf".to_string());
    args.push(preset.crf().to_string());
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
    cancel_flag: &AtomicBool,
    on_progress: &mut dyn FnMut(f64, &str),
) -> Result<(), String> {
    // Validate input exists
    if !Path::new(input_file).exists() {
        return Err(format!("Input file not found: {}", input_file));
    }

    // Probe duration for video files to enable progress reporting
    let total_duration = if crate::converter::file_category(input_file) == "video" {
        crate::ffmpeg::get_duration(ffprobe_path, input_file)
    } else {
        None
    };

    // Ensure output directory exists
    if !ensure_output_dir(output_file) {
        return Err(format!("Could not create output directory for: {}", output_file));
    }

    let args = build_args(input_file, output_file, preset);
    crate::ffmpeg::run_ffmpeg_with_progress(
        ffmpeg_path,
        &args.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
        total_duration,
        cancel_flag,
        on_progress,
    )
}

/// Validates that input and output are not the same file, and input exists.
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
            // Output doesn't exist yet; compare by normalized path string
            let out_norm = output_path.to_string_lossy().to_lowercase();
            let in_norm = in_can.to_string_lossy().to_lowercase();
            if in_norm == out_norm {
                return Err("Input and output files must be different".to_string());
            }
        }
        _ => {}
    }

    Ok(())
}
