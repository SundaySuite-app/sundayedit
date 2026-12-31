//! Captions in the picture: the finished MP4, and a still of exactly how it will look. Both go
//! through ffmpeg's `ass` filter with the file `export::write_ass` makes.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::error::{AppError, AppResult};
use crate::model::Project;
use crate::services::export::write_ass;
use crate::services::video::ffmpeg_path;

/// Escape a path for use inside an ffmpeg filter: once for the option, once for the graph.
fn filter_path(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let mut out = String::new();
    for c in s.chars() {
        match c {
            ':' => out.push_str("\\\\:"),
            '\'' => out.push_str("\\\\\\'"),
            '[' | ']' | ',' | ';' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

/// A temporary ASS file, removed again whatever happens.
struct AssFile(PathBuf);

impl AssFile {
    fn new(p: &Project) -> AppResult<Self> {
        let path = std::env::temp_dir().join(format!("sundayedit-{}.ass", uuid::Uuid::now_v7()));
        std::fs::write(&path, write_ass(p))?;
        Ok(Self(path))
    }
}

impl Drop for AssFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Video encoders to try, best first. The last one always works.
fn encoders() -> &'static [&'static str] {
    if cfg!(target_os = "macos") {
        &["h264_videotoolbox", "libx264"]
    } else if cfg!(target_os = "windows") {
        &["h264_nvenc", "h264_qsv", "h264_amf", "libx264"]
    } else {
        &["libx264"]
    }
}

/// Bits per second for hardware encoders, which need a target. Generous for «like the
/// original»: a re-encode should not be visible.
fn bitrate(p: &Project, small: bool) -> i64 {
    let fps = if p.video_fps > 0.0 {
        p.video_fps.min(60.0)
    } else {
        25.0
    };
    let pixels = f64::from(p.video_width) * f64::from(p.video_height) * f64::from(fps);
    let per_pixel = if small { 0.05 } else { 0.18 };
    ((pixels * per_pixel) as i64).max(1_500_000)
}

fn args(
    p: &Project,
    ass: &Path,
    out: &Path,
    encoder: &str,
    small: bool,
    audio: &str,
) -> Vec<String> {
    let mut filter = String::new();
    // «Smaller file»: at most 1080 lines on the shorter side.
    if small && p.video_width.min(p.video_height) > 1080 {
        filter.push_str(if p.video_width >= p.video_height {
            "scale=-2:1080,"
        } else {
            "scale=1080:-2,"
        });
    }
    // H.264 wants even sizes; a phone or screen recording can have odd ones.
    filter.push_str("crop=trunc(iw/2)*2:trunc(ih/2)*2,ass=");
    filter.push_str(&filter_path(ass));
    let mut a: Vec<String> = ["-v", "error", "-nostdin", "-y", "-i", &p.video_path, "-vf"]
        .map(String::from)
        .to_vec();
    a.push(filter);
    a.extend(["-map", "0:v:0", "-map", "0:a?", "-c:v", encoder].map(String::from));
    if encoder == "libx264" {
        a.extend(["-crf", if small { "24" } else { "18" }, "-preset", "medium"].map(String::from));
    } else {
        a.extend(["-b:v".into(), bitrate(p, small).to_string()]);
    }
    a.extend(["-pix_fmt", "yuv420p", "-c:a", audio].map(String::from));
    if audio == "aac" {
        a.extend(["-b:a", "192k"].map(String::from));
    }
    a.extend(
        [
            "-movflags",
            "+faststart",
            "-progress",
            "pipe:1",
            "-f",
            "mp4",
        ]
        .map(String::from),
    );
    a.push(out.to_string_lossy().into_owned());
    a
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Run ffmpeg to the end. Returns its error text if it fails.
fn run(
    args: &[String],
    duration_ms: i64,
    progress: &dyn Fn(f32),
    cancel: &AtomicBool,
) -> AppResult<Result<(), String>> {
    let mut child = Running(
        Command::new(ffmpeg_path())
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| AppError::Internal(format!("failed to launch ffmpeg: {e}")))?,
    );
    let errors = child.0.stderr.take().map(|e| {
        std::thread::spawn(move || {
            BufReader::new(e)
                .lines()
                .map_while(Result::ok)
                .take(200)
                .collect::<Vec<_>>()
                .join("\n")
        })
    });
    if let Some(out) = child.0.stdout.take() {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if cancel.load(Ordering::Relaxed) {
                return Err(AppError::Cancelled);
            }
            if let Some(us) = line.strip_prefix("out_time_us=")
                && let Ok(us) = us.parse::<f32>()
            {
                progress((us / 1000.0 / duration_ms.max(1) as f32).clamp(0.0, 1.0));
            }
        }
    }
    let ok = child.0.wait()?.success();
    let text = errors.and_then(|t| t.join().ok()).unwrap_or_default();
    Ok(if ok { Ok(()) } else { Err(text) })
}

/// Burn the captions into a copy of the video at `out`. The original is only read. A run that
/// fails or is stopped leaves nothing behind.
pub fn render(
    p: &Project,
    out: &Path,
    small: bool,
    progress: &dyn Fn(f32),
    cancel: &AtomicBool,
) -> AppResult<()> {
    if !Path::new(&p.video_path).exists() {
        return Err(AppError::VideoMissing(p.video_path.clone()));
    }
    let ass = AssFile::new(p)?;
    let part = out.with_extension("mp4.part");
    let result = (|| {
        let mut last = String::new();
        // Copy the sound as it is if MP4 can hold it, else convert it.
        for encoder in encoders() {
            for audio in ["copy", "aac"] {
                let a = args(p, &ass.0, &part, encoder, small, audio);
                match run(&a, p.video_duration_ms, progress, cancel)? {
                    Ok(()) => return Ok(()),
                    Err(e) if e.contains("No space left") => return Err(AppError::DiskFull),
                    Err(e) => last = e,
                }
            }
        }
        Err(AppError::Internal(format!("ffmpeg burn-in failed: {last}")))
    })();
    if result.is_ok() {
        std::fs::rename(&part, out)?;
    } else {
        let _ = std::fs::remove_file(&part);
    }
    result
}

/// One frame with its caption, as JPEG: what the finished video will look like at `at_ms`.
pub fn still(p: &Project, at_ms: i64) -> AppResult<Vec<u8>> {
    let ass = AssFile::new(p)?;
    let seconds = format!("{:.3}", at_ms.max(0) as f64 / 1000.0);
    let has_picture = p.video_width > 0 && Path::new(&p.video_path).exists();
    let mut a: Vec<String> = ["-v", "error", "-nostdin"].map(String::from).to_vec();
    if has_picture {
        a.extend(["-ss", &seconds, "-i", &p.video_path].map(String::from));
    } else {
        a.extend(["-f", "lavfi", "-i", "color=0x2A3B3F:s=1920x1080"].map(String::from));
    }
    // Seeking resets the clock to zero, so set it back before the captions are drawn.
    a.extend([
        "-vf".into(),
        format!(
            "setpts=PTS+{seconds}/TB,ass={},scale='min(1280,iw)':-2",
            filter_path(&ass.0)
        ),
    ]);
    a.extend(["-frames:v", "1", "-q:v", "3", "-f", "mjpeg", "pipe:1"].map(String::from));
    let o = Command::new(ffmpeg_path())
        .args(&a)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| AppError::Internal(format!("failed to launch ffmpeg: {e}")))?;
    if !o.status.success() || o.stdout.is_empty() {
        return Err(AppError::Internal(format!(
            "no preview: {}",
            String::from_utf8_lossy(&o.stderr)
        )));
    }
    Ok(o.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awkward_paths_are_escaped_for_the_filter() {
        assert_eq!(
            filter_path(Path::new("C:\\Ola's [x], y\\a.ass")),
            "C\\\\:/Ola\\\\\\'s \\[x\\]\\, y/a.ass"
        );
    }

    #[test]
    fn the_small_version_is_scaled_down_and_uses_fewer_bits() {
        let mut p = Project::sample();
        (p.video_width, p.video_height) = (3840, 2160);
        let a = args(
            &p,
            Path::new("a.ass"),
            Path::new("o.mp4"),
            "libx264",
            true,
            "copy",
        );
        assert!(a.iter().any(|x| x.starts_with("scale=-2:1080,")));
        assert!(bitrate(&p, true) < bitrate(&p, false));
    }
}
