//! Sound from a recording: a 16 kHz mono WAV for the listeners, and how loud it is over time.

use std::path::Path;
use std::process::Stdio;
use std::sync::{Mutex, PoisonError};

use crate::error::{AppError, AppResult};
use crate::services::asr::chunks::SAMPLE_RATE;
use crate::services::video::{ffmpeg_path, program};

/// Loudness values per second.
pub const PER_SECOND: usize = 20;

/// The queue and the UI can want the same file at the same time. One makes it, the other waits.
static MAKING: Mutex<()> = Mutex::new(());

/// Make `file` unless it is there. It appears only when it is complete, so a file cut short by a
/// power failure is never mistaken for a whole one.
fn make_once(file: &Path, make: impl FnOnce(&Path) -> AppResult<()>) -> AppResult<()> {
    if file.exists() {
        return Ok(());
    }
    let _guard = MAKING.lock().unwrap_or_else(PoisonError::into_inner);
    if file.exists() {
        return Ok(());
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let part = file.with_extension("part");
    if let Err(e) = make(&part) {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    std::fs::rename(&part, file)?;
    Ok(())
}

/// The sound of a recording as a WAV the listeners and the UI can use.
pub fn ensure_audio(source: &Path, audio: &Path) -> AppResult<()> {
    make_once(audio, |part| extract_audio(source, part))
}

/// The loudness of that sound, next to it.
pub fn ensure_loudness(audio: &Path, file: &Path) -> AppResult<()> {
    make_once(file, |part| {
        Ok(std::fs::write(part, loudness(&read_samples(audio)?))?)
    })
}

fn extract_audio(input: &Path, out: &Path) -> AppResult<()> {
    if !input.exists() {
        return Err(AppError::VideoMissing(input.to_string_lossy().to_string()));
    }
    let o = program(ffmpeg_path())
        .args(["-v", "error", "-nostdin", "-y", "-i"])
        .arg(input)
        .args(["-vn", "-ac", "1", "-ar", &SAMPLE_RATE.to_string()])
        .args(["-c:a", "pcm_s16le", "-f", "wav"])
        .arg(out)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| AppError::Internal(format!("failed to launch ffmpeg: {e}")))?;
    if !o.status.success() {
        let text = String::from_utf8_lossy(&o.stderr);
        return Err(if text.contains("No space left") {
            AppError::DiskFull
        } else {
            AppError::Internal(format!("could not read the sound: {text}"))
        });
    }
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

    /// The queue once failed because the list asked for the same sound at the same moment.
    #[test]
    fn two_who_want_the_same_file_both_get_it() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("work/audio.wav");
        let made = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    make_once(&file, |part| {
                        made.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        std::fs::write(part, "half")?;
                        std::thread::sleep(std::time::Duration::from_millis(20));
                        Ok(std::fs::write(part, "whole")?)
                    })
                    .unwrap();
                    assert_eq!(std::fs::read_to_string(&file).unwrap(), "whole");
                });
            }
        });
        assert_eq!(made.into_inner(), 1);
    }

    #[test]
    fn a_failed_attempt_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("audio.wav");
        let failed = make_once(&file, |part| {
            std::fs::write(part, "half")?;
            Err(AppError::DiskFull)
        });
        assert!(failed.is_err());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
