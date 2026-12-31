//! Cutting a recording at quiet moments, and keeping word times sane.
//!
//! On long recordings Whisper decides for itself where the next window starts, and NB-Whisper
//! then skipped up to 25 seconds of speech. Every listener here gets one short piece at a time
//! instead, cut where it is quietest, so nothing can be skipped.

use serde::{Deserialize, Serialize};

use crate::services::doubt::HeardWord;

pub const SAMPLE_RATE: usize = 16_000;
/// Whisper hears 30 s at a time; a little less leaves room for its padding.
pub const WHISPER_PIECE_S: f32 = 28.0;

/// What a listener has heard so far. Saved after every piece, so a run that is cut off goes on
/// where it stopped. The cuts depend only on the sound, so they are the same next time.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Heard {
    pub pieces: usize,
    pub words: Vec<HeardWord>,
}

/// Pieces of at most `max_s` seconds, cut at the quietest point in the last `search_s` seconds
/// of each. The pieces cover the whole recording without gaps.
pub fn quiet_cuts(pcm: &[f32], max_s: f32, search_s: f32) -> Vec<(usize, usize)> {
    if pcm.is_empty() {
        return Vec::new();
    }
    let limit = (max_s * SAMPLE_RATE as f32) as usize;
    let frame = SAMPLE_RATE / 20;
    let energy: Vec<f32> = pcm
        .chunks_exact(frame)
        .map(|c| c.iter().map(|x| x * x).sum::<f32>() / frame as f32)
        .collect();
    let smooth: Vec<f32> = (0..energy.len())
        .map(|i| {
            let v = &energy[i.saturating_sub(3)..(i + 3).min(energy.len())];
            v.iter().sum::<f32>() / v.len() as f32
        })
        .collect();
    let (mut out, mut start) = (Vec::new(), 0);
    while pcm.len() - start > limit {
        let lo = (start + limit - (search_s * SAMPLE_RATE as f32) as usize) / frame;
        let hi = ((start + limit) / frame).min(smooth.len());
        let quietest = (lo..hi)
            .min_by(|&a, &b| smooth[a].total_cmp(&smooth[b]))
            .unwrap_or(lo);
        let cut = quietest * frame + frame / 2;
        out.push((start, cut));
        start = cut;
    }
    out.push((start, pcm.len()));
    out
}

/// Make word times strictly increasing with a positive length. The models round to 10–80 ms,
/// so neighbours can share a timestamp, which `Project::validate` rightly refuses.
pub fn tidy_times(words: &mut [HeardWord]) {
    let mut last_end = 0;
    for w in words {
        w.start_ms = w.start_ms.max(last_end);
        w.end_ms = w.end_ms.max(w.start_ms + 20);
        last_end = w.end_ms;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_land_in_the_quiet_and_cover_everything() {
        // 60 s of noise with a silent half second at 20.0–20.5 s.
        let mut pcm: Vec<f32> = (0..60 * SAMPLE_RATE)
            .map(|i| if i % 2 == 0 { 0.3 } else { -0.3 })
            .collect();
        pcm[20 * SAMPLE_RATE..20 * SAMPLE_RATE + SAMPLE_RATE / 2].fill(0.0);
        let cuts = quiet_cuts(&pcm, 25.0, 8.0);
        let first = cuts[0].1 as f32 / SAMPLE_RATE as f32;
        assert!((20.0..20.5).contains(&first), "cut at {first}");
        assert_eq!(cuts[0].0, 0);
        assert_eq!(cuts.last().unwrap().1, pcm.len());
        assert!(cuts.windows(2).all(|w| w[0].1 == w[1].0));
        assert!(cuts.iter().all(|c| c.1 - c.0 <= 25 * SAMPLE_RATE));
    }

    #[test]
    fn short_and_empty_recordings() {
        assert!(quiet_cuts(&[], 25.0, 8.0).is_empty());
        assert_eq!(quiet_cuts(&[0.0; 100], 25.0, 8.0), [(0, 100)]);
    }

    #[test]
    fn times_become_strictly_increasing() {
        let mut w = vec![
            HeardWord::new("a", 100, 100, 1.0),
            HeardWord::new("b", 100, 90, 1.0),
            HeardWord::new("c", 110, 400, 1.0),
        ];
        tidy_times(&mut w);
        assert!(w.iter().all(|w| w.end_ms > w.start_ms));
        assert!(w.windows(2).all(|p| p[1].start_ms >= p[0].end_ms));
    }
}
