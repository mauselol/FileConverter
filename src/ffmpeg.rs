use std::process::{Command, Stdio};
use std::io::{BufReader, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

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

/// Gets the duration of a media file in seconds using ffprobe.
/// Returns None if the file cannot be probed or duration is unavailable.
pub fn get_duration(ffprobe_path: &str, input_file: &str) -> Option<f64> {
    let mut cmd = Command::new(ffprobe_path);
    cmd.args([
        "-v", "error",
        "-show_entries", "format=duration",
        "-of", "default=noprint_wrappers=1:nokey=1",
        input_file,
    ])
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let output = match cmd.output() {
        Ok(o) => o,
        Err(_) => return None,
    };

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
/// `cancel_flag` is polled while ffmpeg runs; if set, ffmpeg is killed promptly.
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
    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW — prevent ffmpeg from opening a cmd window

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return Err(format!("Failed to start ffmpeg: {}", e)),
    };

    let stderr = match child.stderr.take() {
        Some(s) => s,
        None => return Err("Failed to capture ffmpeg output".to_string()),
    };

    let mut reader = BufReader::new(stderr);
    // Compile the progress regex once, lazily, and handle compile failure gracefully.
    static TIME_RE: OnceLock<Result<regex_lite::Regex, String>> = OnceLock::new();
    let time_re = match TIME_RE.get_or_init(|| {
        regex_lite::Regex::new(r"time=(-?\d+):(\d+):(\d+(?:\.\d+)?)")
            .map_err(|e| format!("Regex compile error: {e}"))
    }) {
        Ok(re) => re,
        Err(e) => return Err(e.clone()),
    };
    let mut stderr_output = String::new();

    // ffmpeg rewrites its progress line in place, separated by '\r', and only ends
    // real messages with '\n'. A line-based reader therefore delivers the whole stats
    // block at once when ffmpeg exits, so split segments on either terminator (empty
    // segments from the '\n' half of a CRLF pair are skipped, and a multi-byte UTF-8
    // character can't straddle a segment boundary because only whole segments decode).
    //
    // The pipe is drained on its own thread so that the loop below can poll the cancel
    // flag even while ffmpeg is not writing anything: a blocking read would otherwise
    // keep a cancel waiting until the next stats update, or until ffmpeg exits.
    let (tx, rx) = mpsc::channel::<Result<String, std::io::Error>>();
    thread::spawn(move || {
        let mut chunk = [0u8; 8192];
        let mut segment: Vec<u8> = Vec::new();
        loop {
            let read = match reader.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) => {
                    let _ = tx.send(Err(e));
                    return;
                }
            };
            for &byte in &chunk[..read] {
                if byte != b'\r' && byte != b'\n' {
                    segment.push(byte);
                    continue;
                }
                if segment.is_empty() {
                    continue;
                }
                let line = String::from_utf8_lossy(&segment).into_owned();
                segment.clear();
                if tx.send(Ok(line)).is_err() {
                    return; // receiver is gone, so the conversion already returned
                }
            }
        }
        // Keep trailing text that ffmpeg ended without a terminator.
        if !segment.is_empty() {
            let _ = tx.send(Ok(String::from_utf8_lossy(&segment).into_owned()));
        }
    });

    let deadline = Instant::now() + Duration::from_secs(1800);
    loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(Ok(line)) => {
                stderr_output.push_str(&line);
                stderr_output.push('\n');
                // A long encode prints megabytes of stats. Only the tail matters for the
                // error message, so keep memory bounded instead of growing forever.
                const MAX_STDERR: usize = 256 * 1024;
                if stderr_output.len() > MAX_STDERR {
                    let mut cut = stderr_output.len() - MAX_STDERR / 2;
                    while cut < stderr_output.len() && !stderr_output.is_char_boundary(cut) {
                        cut += 1;
                    }
                    stderr_output.drain(..cut);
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
            Ok(Err(e)) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("Error reading ffmpeg output: {}", e));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let cancelled = cancel_flag.load(Ordering::Relaxed);
                let timed_out = Instant::now() >= deadline;
                if cancelled || timed_out {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(if cancelled {
                        "Conversion cancelled".to_string()
                    } else {
                        "Conversion timed out after 30 minutes".to_string()
                    });
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    // Final cancellation check after the stream ends.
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
