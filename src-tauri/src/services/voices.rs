//! Who is speaking when: pyannote segmentation + CAM++ voice prints in ONNX Runtime.
//!
//! The recording is read in overlapping 10-second windows. Each window finds up to three
//! voices of its own; a voice print per window voice is clustered across the whole recording,
//! and the windows then vote, frame by frame, on which cluster is speaking.
//!
//! Everything except the two model calls is pure and tested.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use ort::value::Tensor;

use crate::error::{AppError, AppResult};
use crate::services::asr::chunks::SAMPLE_RATE;
use crate::services::diarize::SpeakerTurn;
use crate::services::onnx::open;

const WINDOW: usize = 10 * SAMPLE_RATE;
const HOP: usize = WINDOW / 4;
/// One frame out of the segmentation model, in samples.
const FRAME: usize = 270;
/// Three voices per window, at most two at once.
const LOCAL: usize = 3;
const POWERSET: [[bool; LOCAL]; 7] = [
    [false, false, false],
    [true, false, false],
    [false, true, false],
    [false, false, true],
    [true, true, false],
    [true, false, true],
    [false, true, true],
];
/// Cosine distance under which two voice prints belong to the same person.
const SAME_VOICE: f32 = 0.6;
/// A voice heard for less than this in total is noise, not a participant.
const MIN_VOICE_S: f32 = 4.0;

/// Find the speaker turns in 16 kHz mono `pcm`. `expected` fixes the number of speakers when
/// the user knows it.
pub fn find_turns(
    segmentation: &Path,
    voice_print: &Path,
    pcm: &[f32],
    expected: Option<usize>,
    progress: &dyn Fn(f32),
    cancel: &AtomicBool,
) -> AppResult<Vec<SpeakerTurn>> {
    let mut seg = open(segmentation)?;
    let mut emb = open(voice_print)?;
    let bank = Fbank::new();
    let starts: Vec<usize> = (0..)
        .map(|i| i * HOP)
        .take_while(|&s| s == 0 || s + WINDOW < pcm.len() + HOP)
        .collect();

    let mut windows: Vec<Vec<usize>> = Vec::new(); // class per frame
    let mut prints: Vec<Print> = Vec::new();
    for (wi, &start) in starts.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled);
        }
        let mut x = pcm[start.min(pcm.len())..(start + WINDOW).min(pcm.len())].to_vec();
        x.resize(WINDOW, 0.0);
        let classes = {
            let o = seg.run(ort::inputs![Tensor::from_array((
                [1usize, 1, WINDOW],
                x.clone()
            ))?])?;
            let (shape, y) = o[0].try_extract_tensor::<f32>()?;
            let n = shape[2] as usize;
            y.chunks_exact(n).map(argmax).collect::<Vec<_>>()
        };
        for local in 0..LOCAL {
            // Only where this voice speaks alone, so the print isn't a mix of two people.
            let alone: Vec<usize> = (0..classes.len())
                .filter(|&f| classes[f] == local + 1)
                .collect();
            if alone.len() * FRAME < SAMPLE_RATE / 2 {
                continue;
            }
            let voice: Vec<f32> = alone
                .iter()
                .flat_map(|&f| &x[f * FRAME..((f + 1) * FRAME).min(WINDOW)])
                .copied()
                .collect();
            let (feat, frames) = bank.features(&voice);
            if frames == 0 {
                continue;
            }
            let o = emb.run(ort::inputs![Tensor::from_array(([1, frames, MELS], feat))?])?;
            let v = o[0].try_extract_tensor::<f32>()?.1.to_vec();
            prints.push(Print {
                window: wi,
                local,
                weight: alone.len() as f32,
                v: unit(v),
            });
        }
        windows.push(classes);
        progress((wi + 1) as f32 / starts.len() as f32);
    }
    let labels = cluster(&prints, SAME_VOICE, expected);
    Ok(vote(&windows, &prints, &labels, pcm.len()))
}

/// The voice print of one voice in one window.
struct Print {
    window: usize,
    local: usize,
    weight: f32,
    v: Vec<f32>,
}

fn argmax(x: &[f32]) -> usize {
    (0..x.len())
        .max_by(|&a, &b| x[a].total_cmp(&x[b]))
        .unwrap_or(0)
}

fn unit(mut v: Vec<f32>) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
    v.iter_mut().for_each(|x| *x /= n);
    v
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Agglomerative clustering with average linkage on cosine distance. Returns a dense label per
/// print. Clusters that spoke too little are folded into the nearest real one.
fn cluster(prints: &[Print], same: f32, expected: Option<usize>) -> Vec<usize> {
    let n = prints.len();
    if n == 0 {
        return Vec::new();
    }
    let mut d: Vec<f32> = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..i {
            let x = 1.0 - dot(&prints[i].v, &prints[j].v);
            d[i * n + j] = x;
            d[j * n + i] = x;
        }
    }
    let mut label: Vec<usize> = (0..n).collect();
    let mut size: Vec<f32> = prints.iter().map(|p| p.weight).collect();
    let mut alive: Vec<bool> = vec![true; n];
    let nearest = |d: &[f32], alive: &[bool], i: usize| {
        (0..n)
            .filter(|&j| j != i && alive[j])
            .min_by(|&a, &b| d[i * n + a].total_cmp(&d[i * n + b]))
    };
    let mut near: Vec<Option<usize>> = (0..n).map(|i| nearest(&d, &alive, i)).collect();
    let min_frames = MIN_VOICE_S * SAMPLE_RATE as f32 / FRAME as f32 * (WINDOW / HOP) as f32;
    let mut left = n;
    while left > 1 {
        let Some((i, j)) = (0..n)
            .filter(|&i| alive[i])
            .filter_map(|i| near[i].map(|j| (i, j)))
            .min_by(|a, b| d[a.0 * n + a.1].total_cmp(&d[b.0 * n + b.1]))
        else {
            break;
        };
        let stop = match expected {
            // With a known number, count only voices that really took part.
            Some(k) => {
                (0..n)
                    .filter(|&c| alive[c] && size[c] >= min_frames)
                    .count()
                    <= k.max(1)
                    && d[i * n + j] > same
            }
            None => d[i * n + j] > same,
        };
        if stop {
            break;
        }
        for k in 0..n {
            if alive[k] && k != i && k != j {
                let x = (d[i * n + k] * size[i] + d[j * n + k] * size[j]) / (size[i] + size[j]);
                d[i * n + k] = x;
                d[k * n + i] = x;
            }
        }
        size[i] += size[j];
        alive[j] = false;
        left -= 1;
        for l in &mut label {
            if *l == j {
                *l = i;
            }
        }
        near[i] = nearest(&d, &alive, i);
        for k in 0..n {
            if alive[k] && k != i {
                let gone = near[k] == Some(j) || near[k] == Some(i);
                let closer = near[k].is_none_or(|m| d[k * n + i] < d[k * n + m]);
                if gone {
                    near[k] = nearest(&d, &alive, k);
                } else if closer {
                    near[k] = Some(i);
                }
            }
        }
    }
    // Fold the noise into the nearest participant.
    let mut roots: Vec<usize> = (0..n).filter(|&i| alive[i]).collect();
    roots.sort_by(|&a, &b| size[b].total_cmp(&size[a]));
    let real: Vec<usize> = roots
        .iter()
        .copied()
        .enumerate()
        .filter(|&(rank, c)| {
            rank == 0 || (size[c] >= min_frames && expected.is_none_or(|k| rank < k.max(1)))
        })
        .map(|(_, c)| c)
        .collect();
    label
        .iter()
        .map(|&l| {
            real.iter().position(|&r| r == l).unwrap_or_else(|| {
                (0..real.len())
                    .min_by(|&a, &b| d[l * n + real[a]].total_cmp(&d[l * n + real[b]]))
                    .unwrap_or(0)
            })
        })
        .collect()
}

/// Let the overlapping windows vote per frame, then turn the frames into turns.
fn vote(
    windows: &[Vec<usize>],
    prints: &[Print],
    labels: &[usize],
    samples: usize,
) -> Vec<SpeakerTurn> {
    let speakers = labels.iter().max().map_or(0, |m| m + 1);
    if speakers == 0 {
        return Vec::new();
    }
    let frames = samples.div_ceil(FRAME);
    let mut votes = vec![0u16; frames * speakers];
    let mut seen = vec![0u16; frames];
    let mut owner = vec![[None; LOCAL]; windows.len()];
    for (p, &l) in prints.iter().zip(labels) {
        owner[p.window][p.local] = Some(l);
    }
    for (wi, classes) in windows.iter().enumerate() {
        for (f, &c) in classes.iter().enumerate() {
            let g = (wi * HOP + f * FRAME) / FRAME;
            if g >= frames {
                break;
            }
            seen[g] += 1;
            for (local, who) in owner[wi].iter().enumerate() {
                if let Some(s) = who.filter(|_| POWERSET[c.min(6)][local]) {
                    votes[g * speakers + s] += 1;
                }
            }
        }
    }
    let ms = |f: usize| (f * FRAME * 1000 / SAMPLE_RATE) as i64;
    let mut turns = Vec::new();
    for s in 0..speakers {
        let on = |f: usize| votes[f * speakers + s] * 2 > seen[f];
        let mut mine: Vec<(i64, i64)> = Vec::new();
        for f in (0..frames).filter(|&f| on(f)) {
            match mine.last_mut() {
                // Bridge short pauses inside one person's speech.
                Some(t) if ms(f) - t.1 <= 500 => t.1 = ms(f + 1),
                _ => mine.push((ms(f), ms(f + 1))),
            }
        }
        turns.extend(
            mine.into_iter()
                .filter(|t| t.1 - t.0 >= 250)
                .map(|(start_ms, end_ms)| SpeakerTurn {
                    start_ms,
                    end_ms,
                    speaker: format!("SPEAKER_{s:02}"),
                }),
        );
    }
    turns.sort_by_key(|t| (t.start_ms, t.end_ms));
    turns
}

// ── Kaldi-style filter bank ──────────────────────────────────────────────────

const MELS: usize = 80;
const FFT: usize = 512;
const FRAME_LEN: usize = 400;
const FRAME_SHIFT: usize = 160;

/// 80-band log-mel features, mean-normalised — what the voice-print model was trained on.
struct Fbank {
    window: Vec<f32>,
    /// Per band: first bin and its weights.
    bands: Vec<(usize, Vec<f32>)>,
}

impl Fbank {
    fn new() -> Self {
        let window = (0..FRAME_LEN)
            .map(|i| {
                let a = 2.0 * std::f32::consts::PI * i as f32 / (FRAME_LEN - 1) as f32;
                (0.5 - 0.5 * a.cos()).powf(0.85) // «povey»
            })
            .collect();
        let mel = |hz: f32| 1127.0 * (1.0 + hz / 700.0).ln();
        let (lo, hi) = (mel(20.0), mel(SAMPLE_RATE as f32 / 2.0));
        let step = (hi - lo) / (MELS + 1) as f32;
        let bin_hz = SAMPLE_RATE as f32 / FFT as f32;
        let bands = (0..MELS)
            .map(|b| {
                let left = lo + b as f32 * step;
                let (centre, right) = (left + step, left + 2.0 * step);
                let mut first = 0;
                let mut w = Vec::new();
                for k in 0..FFT / 2 {
                    let m = mel(k as f32 * bin_hz);
                    if m > left && m < right {
                        if w.is_empty() {
                            first = k;
                        }
                        w.push(if m <= centre {
                            (m - left) / step
                        } else {
                            (right - m) / step
                        });
                    }
                }
                (first, w)
            })
            .collect();
        Self { window, bands }
    }

    /// Returns (features row by row, number of frames).
    fn features(&self, pcm: &[f32]) -> (Vec<f32>, usize) {
        if pcm.len() < FRAME_LEN {
            return (Vec::new(), 0);
        }
        let frames = 1 + (pcm.len() - FRAME_LEN) / FRAME_SHIFT;
        let mut out = Vec::with_capacity(frames * MELS);
        for f in 0..frames {
            let x = &pcm[f * FRAME_SHIFT..f * FRAME_SHIFT + FRAME_LEN];
            let mean = x.iter().sum::<f32>() / FRAME_LEN as f32;
            let mut re = vec![0.0f32; FFT];
            let mut im = vec![0.0f32; FFT];
            for i in (0..FRAME_LEN).rev() {
                let prev = x[i.saturating_sub(1)] - mean;
                re[i] = ((x[i] - mean) - 0.97 * prev) * self.window[i];
            }
            fft(&mut re, &mut im);
            for (first, w) in &self.bands {
                let e: f32 = w
                    .iter()
                    .enumerate()
                    .map(|(k, w)| w * (re[first + k].powi(2) + im[first + k].powi(2)))
                    .sum();
                out.push(e.max(f32::EPSILON).ln());
            }
        }
        for b in 0..MELS {
            let mean = (0..frames).map(|f| out[f * MELS + b]).sum::<f32>() / frames as f32;
            (0..frames).for_each(|f| out[f * MELS + b] -= mean);
        }
        (out, frames)
    }
}

/// In-place radix-2 FFT. The length must be a power of two.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let a = -2.0 * std::f32::consts::PI / len as f32;
        for k in 0..len / 2 {
            let (s, c) = (a * k as f32).sin_cos();
            for i in (k..n).step_by(len) {
                let h = i + len / 2;
                let (x, y) = (re[h] * c - im[h] * s, re[h] * s + im[h] * c);
                (re[h], im[h]) = (re[i] - x, im[i] - y);
                re[i] += x;
                im[i] += y;
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn print(window: usize, local: usize, v: [f32; 3]) -> Print {
        Print {
            window,
            local,
            weight: 500.0,
            v: unit(v.to_vec()),
        }
    }

    #[test]
    fn a_pure_tone_lands_in_one_bin() {
        let mut re: Vec<f32> = (0..FFT)
            .map(|i| (2.0 * std::f32::consts::PI * 32.0 * i as f32 / FFT as f32).cos())
            .collect();
        let mut im = vec![0.0; FFT];
        fft(&mut re, &mut im);
        let power: Vec<f32> = (0..FFT / 2).map(|k| re[k].hypot(im[k])).collect();
        assert_eq!(argmax(&power), 32);
        assert!((power[32] - 256.0).abs() < 0.1 && power[40] < 0.1);
    }

    #[test]
    fn two_voices_become_two_labels() {
        let p: Vec<Print> = (0..8)
            .map(|i| {
                let e = i as f32 * 0.02;
                if i % 2 == 0 {
                    print(i, 0, [1.0, e, 0.0])
                } else {
                    print(i, 0, [0.0, e, 1.0])
                }
            })
            .collect();
        let l = cluster(&p, SAME_VOICE, None);
        assert!(l.iter().enumerate().all(|(i, &x)| x == l[i % 2]));
        assert_ne!(l[0], l[1]);
        assert!(cluster(&p, SAME_VOICE, Some(1)).iter().all(|&x| x == 0));
    }

    #[test]
    fn a_cough_is_not_a_participant() {
        let mut p: Vec<Print> = (0..8).map(|i| print(i, 0, [1.0, 0.0, 0.0])).collect();
        p.push(Print {
            weight: 30.0,
            ..print(3, 1, [0.0, 1.0, 0.0])
        });
        assert!(cluster(&p, SAME_VOICE, None).iter().all(|&x| x == 0));
    }

    #[test]
    fn votes_become_turns() {
        // One 10 s window: the first voice for five seconds, then the second.
        let half = WINDOW / FRAME / 2;
        let classes: Vec<usize> = (0..2 * half)
            .map(|f| if f < half { 1 } else { 2 })
            .collect();
        let p = vec![print(0, 0, [1.0, 0.0, 0.0]), print(0, 1, [0.0, 1.0, 0.0])];
        let t = vote(&[classes], &p, &[0, 1], WINDOW);
        assert_eq!(t.len(), 2);
        assert_eq!(
            (t[0].speaker.as_str(), t[1].speaker.as_str()),
            ("SPEAKER_00", "SPEAKER_01")
        );
        assert!((t[0].end_ms - 5000).abs() < 50 && (t[1].start_ms - 5000).abs() < 50);
        assert!(vote(&[], &[], &[], 0).is_empty());
    }
}
