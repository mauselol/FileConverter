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

/// Output extensions produced by a video encoder. Two-pass encoding only applies to these;
/// passing -pass to an image or audio muxer makes ffmpeg fail.
pub const VIDEO_TARGETS: &[&str] = &["mp4", "mkv", "webm", "avi", "mov"];

/// Image extensions recognized by the converter.
pub(crate) const IMAGE_EXTS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "bmp", "tiff", "tif", "gif", "ico", "heic", "avif",
];

/// Video extensions recognized by the converter.
pub(crate) const VIDEO_EXTS: &[&str] = &[
    "mp4", "mkv", "webm", "avi", "mov", "wmv", "flv", "m4v", "mpeg", "mpg", "ts", "m2ts",
];

/// Audio-only extensions recognized by the converter.
pub(crate) const AUDIO_EXTS: &[&str] = &[
    "mp3", "wav", "flac", "ogg", "aac", "m4a", "opus", "wma",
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

/// Ensures the output file's parent directory exists. Returns false on failure.
pub fn ensure_output_dir(output_file: &str) -> bool {
    if let Some(parent) = Path::new(output_file).parent() {
        if !parent.as_os_str().is_empty() {
            return fs::create_dir_all(parent).is_ok();
        }
    }
    true
}

/// Characters Windows rejects in a file name (plus control characters) become '_', and
/// trailing dots/spaces are dropped because Windows silently strips them.
pub fn sanitize_file_name(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    while out.ends_with(' ') || out.ends_with('.') {
        out.pop();
    }
    out
}

/// Case-insensitive path identity, enough to spot "same file" on Windows.
fn path_key(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").to_lowercase()
}

/// Builds the output path for `input` in `dir` from `pattern` (`{name}` becomes the input
/// stem) and `target_ext`, skipping the input file itself and every path already in `taken`.
///
/// Nothing here may silently overwrite the source: converting a PNG to PNG with the output
/// folder set to the input folder would otherwise recompress the original in place, and two
/// inputs with the same stem from different folders would overwrite each other.
pub fn build_output_path(
    dir: &str,
    pattern: &str,
    input: &str,
    target_ext: &str,
    taken: &[String],
) -> String {
    let input_path = Path::new(input);
    let stem = input_path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let ext = target_ext.trim_start_matches('.').to_lowercase();
    let pattern = if pattern.trim().is_empty() {
        "{name}"
    } else {
        pattern
    };
    let mut base = sanitize_file_name(&pattern.replace("{name}", &stem));
    if base.is_empty() {
        base = sanitize_file_name(&stem);
    }
    if base.is_empty() {
        base = "output".to_string();
    }

    let mut candidate = Path::new(dir).join(format!("{base}.{ext}"));
    if path_key(&candidate) == path_key(input_path) {
        candidate = Path::new(dir).join(format!("{base} (converted).{ext}"));
    }
    let mut n = 2;
    while taken
        .iter()
        .any(|t| path_key(Path::new(t)) == path_key(&candidate))
    {
        candidate = Path::new(dir).join(format!("{base} ({n}).{ext}"));
        n += 1;
    }
    candidate.to_string_lossy().to_string()
}

/// Where ffmpeg writes its two-pass stats (ffmpeg2pass-0.log and friends).
fn passlog_prefix() -> String {
    // Per process: two instances converting at once must not share (and delete) the same
    // stats files.
    std::env::temp_dir()
        .join(format!("fileconverterrust_pass_{}", std::process::id()))
        .to_string_lossy()
        .to_string()
}

/// Deletes this process's two-pass stats files. Scoped to our own pid so a second
/// instance converting at the same time keeps its stats.
fn cleanup_pass_logs() {
    let prefix = format!("fileconverterrust_pass_{}", std::process::id());
    if let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with(&prefix) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// Audio bitrate in kbps for a preset. Audio gets its own scale: reusing the video
/// bitrate makes libopus refuse the encoder (and makes AAC clamp every frame).
fn audio_bitrate_kbps(preset: Preset, custom_quality: u8) -> u32 {
    match preset {
        Preset::Small => 96,
        Preset::Medium => 128,
        Preset::High => 192,
        Preset::Max => 256,
        Preset::Custom => 64 + custom_quality as u32 * 192 / 100,
    }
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

    // Two-pass encoding is a video-encoder feature: for an image or audio output the -pass
    // options mean nothing and can make ffmpeg fail, so ignore the flag there.
    let two_pass = two_pass && VIDEO_TARGETS.contains(&out_ext.as_str());

    if IMAGE_EXTS.contains(&out_ext.as_str()) {
        build_image_args(&mut args, &out_ext, preset, custom_quality);
    } else if AUDIO_EXTS.contains(&out_ext.as_str()) {
        build_audio_args(&mut args, &out_ext, preset, custom_quality, strip_metadata);
    } else {
        build_video_args(
            &mut args,
            &out_ext,
            preset,
            custom_quality,
            use_hw,
            hw_accel,
            two_pass,
        );
    }

    let out = if two_pass && pass == 1 { "-".to_string() } else { output_file.to_string() };
    if two_pass && pass == 1 {
        args.push("-f".to_string());
        args.push("null".to_string());
    }
    if two_pass {
        // Keep ffmpeg's stats files out of the app's folder (and out of the user's project).
        args.push("-passlogfile".to_string());
        args.push(passlog_prefix());
        args.push("-pass".to_string());
        args.push(pass.to_string());
    }
    args.push(out);
    args
}

fn build_image_args(args: &mut Vec<String>, ext: &str, preset: Preset, custom_quality: u8) {
    match ext {
        "png" => {
            // PNG is lossless, so the slider picks compression effort instead of quality.
            let level = match preset {
                Preset::Small => 3,
                Preset::Medium => 6,
                Preset::High => 8,
                Preset::Max => 9,
                Preset::Custom => (custom_quality as u32 * 9 / 100).min(9) as u8,
            };
            args.push("-compression_level".to_string());
            args.push(level.to_string());
        }
        "webp" => {
            // libwebp reads -q:v as a 0-31 mpeg-style qscale, which produced very low
            // quality files; its own knob is -quality (0-100, higher is better).
            let q = match preset {
                Preset::Small => 50,
                Preset::Medium => 75,
                Preset::High => 90,
                Preset::Max => 100,
                Preset::Custom => custom_quality.clamp(1, 100),
            };
            args.push("-quality".to_string());
            args.push(q.to_string());
        }
        "avif" => {
            // libaom takes -crf (0-63, lower is better); -q:v is not an AV1 option.
            let crf = match preset {
                Preset::Small => 45,
                Preset::Medium => 32,
                Preset::High => 22,
                Preset::Max => 10,
                Preset::Custom => ((100 - custom_quality.min(100)) as u32 * 63 / 100) as i32,
            };
            args.push("-crf".to_string());
            args.push(crf.to_string());
            // Pure constant quality needs a zero target bitrate, and libaom's default
            // speed setting is painfully slow for still images.
            args.push("-b:v".to_string());
            args.push("0".to_string());
            args.push("-cpu-used".to_string());
            args.push("6".to_string());
        }
        _ => {
            // JPEG and the rest use ffmpeg's 1-31 qscale (lower is better).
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
}

fn build_audio_args(
    args: &mut Vec<String>,
    ext: &str,
    preset: Preset,
    custom_quality: u8,
    strip_metadata: bool,
) {
    // Audio-only: map audio + optional cover art, preserve metadata.
    // The '?' makes the map optional so a video without an audio track fails with
    // ffmpeg's own "does not contain any stream" error instead of an invalid -map.
    args.push("-map".to_string());
    args.push("0:a?".to_string());
    // Only map video (cover art) for containers that support it (e.g. m4a).
    // Pure audio formats like flac/mp3/wav/ogg don't support video streams.
    if ext == "m4a" {
        args.push("-map".to_string());
        args.push("0:v?".to_string());
        args.push("-c:v".to_string());
        args.push("copy".to_string());
    }
    // Global metadata is copied by default; when the user asked for a clean file the
    // -map_metadata -1 from build_args has to stay the last word.
    if !strip_metadata {
        args.push("-map_metadata".to_string());
        args.push("0".to_string());
    }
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
    if codec == "libopus" {
        // libopus rejects -q:a (Invalid argument), so pick a bitrate instead.
        args.push("-b:a".to_string());
        args.push((audio_bitrate_kbps(preset, custom_quality) * 1000).to_string());
    } else if codec != "copy" && codec != "flac" && codec != "pcm_s16le" {
        // Audio quality via -q:a for codecs that support it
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

fn build_video_args(
    args: &mut Vec<String>,
    ext: &str,
    preset: Preset,
    custom_quality: u8,
    use_hw: bool,
    hw_accel: &str,
    two_pass: bool,
) {
    let (video_codec, audio_codec, container_args) = match ext {
        "mp4" | "mov" => ("libx264", "aac", vec!["-movflags".to_string(), "+faststart".to_string()]),
        "mkv" => ("libx265", "libopus", vec![]),
        "webm" => ("libvpx-vp9", "libopus", vec![]),
        "avi" => ("mpeg4", "mp3", vec![]),
        _ => ("libx264", "aac", vec![]),
    };

    if use_hw {
        args.push("-hwaccel".to_string());
        args.push(hw_accel.to_string());
    }

    // Custom has no preset bitrate, so derive one from the same 0-100 slider; otherwise the
    // percentage the UI shows has no effect on a two-pass encode.
    let video_bitrate_kbps = match preset {
        Preset::Custom => 300 + custom_quality as u32 * 97,
        _ => preset.bitrate_kbps(),
    };

    args.push("-c:v".to_string());
    args.push(video_codec.to_string());
    if two_pass {
        // Two-pass is rate controlled: a CRF contradicts the first pass's stats and the
        // encoder refuses to open ("constant rate-factor is incompatible with 2pass").
        args.push("-b:v".to_string());
        args.push((video_bitrate_kbps * 1000).to_string());
    } else {
        args.push("-crf".to_string());
        let crf = match preset {
            Preset::Custom => Preset::crf_from_quality(custom_quality),
            _ => preset.crf(),
        };
        args.push(crf.to_string());
        args.push("-b:v".to_string());
        args.push((video_bitrate_kbps * 1000).to_string());
    }
    args.push("-preset".to_string());
    args.push(preset.preset_speed().to_string());
    args.push("-c:a".to_string());
    args.push(audio_codec.to_string());
    args.push("-b:a".to_string());
    args.push((audio_bitrate_kbps(preset, custom_quality) * 1000).to_string());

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

    // Probe the duration for timed media only: images have no duration, and probing every
    // file in a large image batch just spawns one ffprobe per picture for nothing.
    let total_duration = match file_category(input_file) {
        "video" | "audio" => crate::ffmpeg::get_duration(ffprobe_path, input_file),
        _ => None,
    };

    // Ensure output directory exists
    if !ensure_output_dir(output_file) {
        return Err(format!("Could not create output directory for: {}", output_file));
    }

    let video_output = VIDEO_TARGETS.contains(&ext_of(output_file).as_str());
    let result = if two_pass && video_output {
        let args1 = build_args(input_file, output_file, preset, custom_quality, strip_metadata, true, 1, use_hw, hw_accel);
        let args2 = build_args(input_file, output_file, preset, custom_quality, strip_metadata, true, 2, use_hw, hw_accel);
        // The first pass is invisible in the file, so it fills the first half of the bar and
        // the real encode the second half; otherwise progress snaps to 100% and starts over.
        let mut first_pass = |pct: f64, line: &str| on_progress(pct / 2.0, line);
        let r1 = crate::ffmpeg::run_ffmpeg_with_progress(
            ffmpeg_path,
            &args1.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            total_duration,
            cancel_flag,
            &mut first_pass,
        );
        if r1.is_err() {
            // A failed or cancelled first pass leaves its stats file behind.
            cleanup_pass_logs();
            return r1;
        }
        let mut second_pass = |pct: f64, line: &str| on_progress(50.0 + pct / 2.0, line);
        crate::ffmpeg::run_ffmpeg_with_progress(
            ffmpeg_path,
            &args2.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            total_duration,
            cancel_flag,
            &mut second_pass,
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

    if two_pass && video_output {
        cleanup_pass_logs();
    }

    if result.is_err() {
        // Do not leave a half-written file behind: "skip existing" would treat it as
        // done, and the user would find an empty .mkv next to the original.
        if Path::new(output_file).exists() {
            let _ = fs::remove_file(output_file);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_forbidden_characters() {
        assert_eq!(sanitize_file_name("a:b*c?d"), "a_b_c_d");
        assert_eq!(sanitize_file_name("trailing. . "), "trailing");
    }

    #[test]
    fn pattern_uses_the_input_stem() {
        let p = build_output_path("C:\\out", "{name}_small", "C:\\in\\photo.png", "jpg", &[]);
        assert_eq!(p, "C:\\out\\photo_small.jpg");
    }

    #[test]
    fn never_targets_the_input_file() {
        let p = build_output_path("C:\\in", "{name}", "C:\\in\\photo.png", "png", &[]);
        assert_eq!(p, "C:\\in\\photo (converted).png");
    }

    #[test]
    fn empty_pattern_falls_back_to_the_file_name() {
        let p = build_output_path("C:\\out", "   ", "C:\\in\\clip.mp4", "mkv", &[]);
        assert_eq!(p, "C:\\out\\clip.mkv");
    }

    #[test]
    fn duplicate_stems_get_a_suffix() {
        let first = build_output_path("C:\\out", "{name}", "C:\\a\\clip.mp4", "mkv", &[]);
        let second = build_output_path(
            "C:\\out",
            "{name}",
            "C:\\b\\clip.mp4",
            "mkv",
            &[first.clone()],
        );
        assert_eq!(first, "C:\\out\\clip.mkv");
        assert_eq!(second, "C:\\out\\clip (2).mkv");
    }

    #[test]
    fn a_constant_pattern_still_yields_unique_files() {
        let a = build_output_path("C:\\out", "fixed", "C:\\a\\one.png", "jpg", &[]);
        let b = build_output_path("C:\\out", "fixed", "C:\\a\\two.png", "jpg", &[a.clone()]);
        assert_eq!(a, "C:\\out\\fixed.jpg");
        assert_eq!(b, "C:\\out\\fixed (2).jpg");
    }

    #[test]
    fn two_pass_stats_land_in_the_temp_folder() {
        let args = build_args("in.mp4", "out.mp4", Preset::Medium, 55, false, true, 1, false, "auto");
        let joined = args.join(" ");
        assert!(joined.contains("-passlogfile"), "{joined}");
        assert!(joined.contains("fileconverterrust_pass"), "{joined}");
    }

    #[test]
    fn custom_quality_changes_the_two_pass_bitrate() {
        fn bitrate(args: &[String]) -> u64 {
            let i = args.iter().position(|a| a == "-b:v").expect("-b:v");
            args[i + 1].parse().expect("numeric bitrate")
        }
        let low = build_args("in.mp4", "out.mp4", Preset::Custom, 10, false, true, 1, false, "auto");
        let high = build_args("in.mp4", "out.mp4", Preset::Custom, 90, false, true, 1, false, "auto");
        assert!(bitrate(&high) > bitrate(&low), "{} vs {}", bitrate(&high), bitrate(&low));
    }

    #[test]
    fn two_pass_drops_crf_in_favour_of_a_bitrate() {
        let args = build_args("in.mp4", "out.mp4", Preset::Medium, 55, false, true, 1, false, "auto");
        let joined = args.join(" ");
        assert!(!joined.contains("-crf"), "{joined}");
        assert!(joined.contains("-b:v 2500000"), "{joined}");
    }

    #[test]
    fn two_pass_is_ignored_for_non_video_outputs() {
        let args = build_args("in.png", "out.png", Preset::Medium, 55, false, true, 1, false, "auto");
        assert!(!args.iter().any(|a| a == "-pass"));
        let args = build_args("in.mp4", "out.mp4", Preset::Medium, 55, false, true, 1, false, "auto");
        assert!(args.iter().any(|a| a == "-pass"));
    }

    #[test]
    fn webp_uses_its_own_quality_option() {
        let args = build_args("in.png", "out.webp", Preset::Medium, 55, false, false, 2, false, "auto");
        let joined = args.join(" ");
        assert!(joined.contains("-quality 75"), "{joined}");
        assert!(!joined.contains("-q:v"), "{joined}");
    }

    #[test]
    fn strip_metadata_is_not_undone_for_audio() {
        let args = build_args("in.mp3", "out.mp3", Preset::Medium, 55, true, false, 2, false, "auto");
        let joined = args.join(" ");
        assert!(joined.contains("-map_metadata -1"), "{joined}");
        assert!(!joined.contains("-map_metadata 0"), "{joined}");
    }
}
