use std::process::{Command, Stdio};
use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicBool, Ordering};

/// Locates the ffmpeg executable on the system PATH.
pub fn find_ffmpeg() -> Option<String> {
    which::which("ffmpeg")
        .ok()
        .map(|p| p.to_string_lossy().to_string())
}

/// Locates the ffprobe executable on the system PATH.
pub fn find_ffprobe() -> Option<String> {
    which::which("ffprobe")
        .ok()
        .map(|p| p.to_string_lossy().to_string())
}

/// Checks whether ffmpeg and ffprobe are both available on the system.
pub fn ffmpeg_available() -> bool {
    find_ffmpeg().is_some() && find_ffprobe().is_some()
}

/// Gets the duration of a media file in seconds using ffprobe.
/// Returns None if the file cannot be probed or duration is unavailable.
pub fn get_duration(ffprobe_path: &str, input_file: &str) -> Option<f64> {
    let output = Command::new(ffprobe_path)
        .args([
            "-v", "error",
            "-show_entries", "format=duration",
            "-of", "default=noprint_wrappers=1:nokey=1",
            input_file,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return None;
    }
    trimmed.parse::<f64>().ok()
}

/// Runs ffmpeg with the given arguments, calling `on_progress` with a value
/// between 0.0 and 100.0 as conversion progresses.
///
/// Returns `Ok(())` on success, or `Err(String)` with the ffmpeg stderr output
/// (useful for showing the user what went wrong).
/// `cancel_flag` is checked between stderr lines; if set, ffmpeg is killed.
pub fn run_ffmpeg_with_progress<F>(
    ffmpeg_path: &str,
    args: &[&str],
    total_duration: Option<f64>,
    cancel_flag: &AtomicBool,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(f64, &str),
{
    let mut cmd = Command::new(ffmpeg_path);
    cmd.args(args)
        .stdout(Stdio::null()) // don't pipe stdout to avoid pipe-buffer deadlock
        .stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return Err(format!("Failed to start ffmpeg: {}", e)),
    };

    let stderr = match child.stderr.take() {
        Some(s) => s,
        None => return Err("Failed to capture ffmpeg output".to_string()),
    };

    let reader = BufReader::new(stderr);
    let time_re = regex_lite::Regex::new(r"time=(\d+):(\d+):(\d+(?:\.\d+)?)").unwrap();
    let mut stderr_output = String::new();

    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(e) => return Err(format!("Error reading ffmpeg output: {}", e)),
        };
        stderr_output.push_str(&line);
        stderr_output.push('\n');

        // Check cancellation between lines
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Conversion cancelled".to_string());
        }

        if let Some(caps) = time_re.captures(&line) {
            if let Some(duration) = total_duration {
                if duration > 0.0 {
                    let h: f64 = caps[1].parse().unwrap_or(0.0);
                    let m: f64 = caps[2].parse().unwrap_or(0.0);
                    let s: f64 = caps[3].parse().unwrap_or(0.0);
                    let current = h * 3600.0 + m * 60.0 + s;
                    let pct = (current / duration * 100.0).clamp(0.0, 100.0);
                    on_progress(pct, &line);
                }
            }
        }
    }

    // Final cancellation check after stream ends
    if cancel_flag.load(Ordering::Relaxed) {
        let _ = child.kill();
        let _ = child.wait();
        return Err("Conversion cancelled".to_string());
    }

    let status = child.wait().map(|s| s.success()).unwrap_or(false);
    if status {
        on_progress(100.0, "complete");
        Ok(())
    } else {
        Err(format!(
            "ffmpeg conversion failed (exit code non-zero):\n{}",
            stderr_output
        ))
    }
}
