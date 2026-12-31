//! Sound from a recording: a 16 kHz mono WAV for the listeners, and how loud it is over time.

use std::path::Path;
use std::process::{Command, Stdio};

use crate::error::{AppError, AppResult};
use crate::services::asr::chunks::SAMPLE_RATE;
use crate::services::video::ffmpeg_path;

/// Loudness values per second.
pub const PER_SECOND: usize = 20;

/// Extract the sound to `out`. It appears there only when it is complete, so a file cut short by
/// a power failure is never mistaken for a whole one.
pub fn extract_audio(input: &Path, out: &Path) -> AppResult<()> {
    if !input.exists() {
        return Err(AppError::VideoMissing(input.to_string_lossy().to_string()));
    }
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let part = out.with_extension("part");
    let o = Command::new(ffmpeg_path())
        .args(["-v", "error", "-nostdin", "-y", "-i"])
        .arg(input)
        .args(["-vn", "-ac", "1", "-ar", &SAMPLE_RATE.to_string()])
        .args(["-c:a", "pcm_s16le", "-f", "wav"])
        .arg(&part)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| AppError::Internal(format!("failed to launch ffmpeg: {e}")))?;
    if !o.status.success() {
        let _ = std::fs::remove_file(&part);
        let text = String::from_utf8_lossy(&o.stderr);
        return Err(if text.contains("No space left") {
            AppError::DiskFull
        } else {
            AppError::Internal(format!("could not read the sound: {text}"))
        });
    }
    std::fs::rename(&part, out)?;
    Ok(())
}

/// The samples of a WAV made by `extract_audio`, as -1..1.
pub fn read_samples(path: &Path) -> AppResult<Vec<f32>> {
    let bad = |e: hound::Error| AppError::Internal(format!("could not read the WAV: {e}"));
    let reader = hound::WavReader::open(path).map_err(bad)?;
    reader
        .into_samples::<i16>()
        .map(|s| s.map(|v| f32::from(v) / 32768.0).map_err(bad))
        .collect()
}

/// The loudest sample in each twentieth of a second, 0..255, with the loudest of all at 255.
pub fn loudness(pcm: &[f32]) -> Vec<u8> {
    let peaks: Vec<f32> = pcm
        .chunks(SAMPLE_RATE / PER_SECOND)
        .map(|c| c.iter().fold(0.0f32, |m, x| m.max(x.abs())))
        .collect();
    let max = peaks.iter().copied().fold(0.01, f32::max);
    peaks.iter().map(|p| (p / max * 255.0) as u8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loudness_follows_the_sound() {
        let mut pcm = vec![0.0; SAMPLE_RATE];
        pcm[SAMPLE_RATE / 2] = -0.5;
        let l = loudness(&pcm);
        assert_eq!(l.len(), PER_SECOND);
        assert_eq!(l[10], 255);
        assert_eq!(l.iter().filter(|&&x| x > 0).count(), 1);
    }
}
