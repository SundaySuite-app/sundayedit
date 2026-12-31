//! Words → captions people can read.
//!
//! Every way of cutting the text is weighed at once, and the best one is chosen: whole
//! sentences and phrases rather than «it comes to advising / the government», one voice at a
//! time, and enough time to read. The limits follow what broadcasters use.

use crate::model::{Caption, Word};
use crate::services::diarize::SpeakerTurn;

/// Two lines of 42 characters.
const MAX_CHARS: usize = 84;
const MAX_MS: i64 = 7_000;
/// Shorter than this is a flash.
const MIN_MS: i64 = 1_000;
/// Characters a second most adults can follow. The editor marks faster ones.
const MAX_CPS: f32 = 17.0;
/// A caption may stay up this long after the last word, if nobody else is speaking.
const LINGER_MS: i64 = 1_500;

/// Words that belong with the one after them. A caption should not end on one.
const LEANS_ON_NEXT: &[&str] = &[
    // Norwegian, Bokmål and Nynorsk
    "og", "eller", "men", "at", "som", "å", "i", "på", "til", "for", "fra", "frå", "med", "av",
    "om", "ved", "under", "over", "mellom", "uten", "utan", "etter", "før", "mot", "hos", "en",
    "ei", "et", "ein", "eit", "den", "det", "de", "dei", "der", "da", "når", "hvis", "viss",
    "fordi", "er", "var", "har", "hadde", "kan", "vil", "skal", "må", "ikke", "ikkje", "min",
    "din", "sin", "vår", "jeg", "eg", "du", "han", "hun", "ho", "vi", "me", "dere", "så", "mer",
    "meir", "veldig", "enn", // English
    "a", "an", "the", "and", "or", "but", "that", "which", "who", "to", "of", "in", "on", "at",
    "by", "with", "from", "about", "into", "as", "if", "when", "because", "is", "are", "was",
    "were", "am", "be", "been", "have", "has", "had", "can", "could", "will", "would", "should",
    "must", "not", "my", "your", "his", "her", "its", "our", "their", "i", "you", "he", "she",
    "it", "we", "they", "i'm", "we're", "it's", "very", "more", "than", "this", "these", "those",
    "so",
];

fn ends_sentence(text: &str) -> bool {
    text.trim_end_matches(['"', '»', '”', ')'])
        .ends_with(['.', '!', '?', '…'])
}

/// What it costs to end a caption after word `i`.
fn break_cost(words: &[Word], i: usize) -> f32 {
    let Some(next) = words.get(i + 1) else {
        return 0.0;
    };
    let text = words[i].text.as_str();
    let pause = next.start_ms - words[i].end_ms;
    if ends_sentence(text) {
        return 0.0;
    }
    let mut cost = if text.ends_with([',', ';', ':', '–', '-']) {
        0.7
    } else if pause >= 400 {
        1.0
    } else {
        2.5
    };
    let plain = |s: &str| {
        s.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
    };
    if LEANS_ON_NEXT.contains(&plain(text).as_str()) {
        cost += 2.5;
    } else if LEANS_ON_NEXT.contains(&plain(&next.text).as_str()) {
        cost -= 0.4; // A new phrase starts here.
    }
    cost
}

/// What it costs to have words `from..=to` as one caption, or `None` if they cannot be.
fn caption_cost(words: &[Word], voices: &[Option<usize>], from: usize, to: usize) -> Option<f32> {
    let span = &words[from..=to];
    let chars = span
        .iter()
        .map(|w| w.text.chars().count() + 1)
        .sum::<usize>()
        - 1;
    let ms = words[to].end_ms - words[from].start_ms;
    if span.len() > 1 && (chars > MAX_CHARS || ms > MAX_MS) {
        return None;
    }
    let mut cost = 1.0 + break_cost(words, to);
    let shown = (end_of(words, from, to) - words[from].start_ms).max(1);
    if shown < MIN_MS {
        cost += 3.0 * (1.0 - shown as f32 / MIN_MS as f32) + 1.0;
    }
    let cps = chars as f32 * 1000.0 / shown as f32;
    cost += (cps - MAX_CPS).max(0.0) * 0.15;
    if chars < 12 && !ends_sentence(&words[to].text) {
        cost += 1.0;
    }
    let whole = ends_sentence(&words[to].text);
    for w in span.windows(2) {
        // The end of one sentence with the start of the next is worse than two whole ones.
        if ends_sentence(&w[0].text) {
            cost += if whole { 0.4 } else { 1.8 };
        }
        let pause = w[1].start_ms - w[0].end_ms;
        if pause > 700 {
            cost += (pause as f32 / 1000.0).min(3.0) * 1.5;
        }
    }
    // The turns are a little off now and then, so one stray word is not a big thing.
    let count = |v| voices[from..=to].iter().filter(|x| **x == Some(v)).count();
    let mut seen: Vec<usize> = voices[from..=to].iter().flatten().copied().collect();
    seen.sort_unstable();
    seen.dedup();
    if seen.len() > 1 {
        let most = seen.iter().map(|&v| count(v)).max().unwrap_or(0);
        let others = seen.iter().map(|&v| count(v)).sum::<usize>() - most;
        cost += if others == 1 { 1.2 } else { 6.0 };
    }
    Some(cost)
}

/// When the caption `from..=to` goes away: with the last word, or a little later if the reader
/// needs it and nobody has started speaking.
fn end_of(words: &[Word], from: usize, to: usize) -> i64 {
    let (start, end) = (words[from].start_ms, words[to].end_ms);
    let chars: usize = words[from..=to]
        .iter()
        .map(|w| w.text.chars().count() + 1)
        .sum();
    let wanted = start + MIN_MS.max((chars as f32 * 1000.0 / MAX_CPS) as i64);
    let latest = words
        .get(to + 1)
        .map_or(end + LINGER_MS, |n| n.start_ms.min(end + LINGER_MS));
    wanted.clamp(end, latest.max(end))
}

/// Cut `words` into captions. `turns` say who speaks when, if that is known. `length_ms` is how
/// long the recording is, and `new_id` names each caption.
pub fn captionize(
    words: Vec<Word>,
    turns: &[SpeakerTurn],
    length_ms: i64,
    now_ms: i64,
    mut new_id: impl FnMut() -> String,
) -> Vec<Caption> {
    let mut names: Vec<&str> = Vec::new();
    let voices: Vec<Option<usize>> = words
        .iter()
        .map(|w| {
            let middle = (w.start_ms + w.end_ms) / 2;
            let t = turns
                .iter()
                .find(|t| t.start_ms <= middle && middle < t.end_ms)?;
            Some(
                names
                    .iter()
                    .position(|n| *n == t.speaker)
                    .unwrap_or_else(|| {
                        names.push(&t.speaker);
                        names.len() - 1
                    }),
            )
        })
        .collect();

    // best[i] is the cheapest way to cut the first i words, and where its last caption starts.
    let mut best: Vec<(f32, usize)> = vec![(0.0, 0)];
    for to in 0..words.len() {
        let mut found = (f32::INFINITY, to);
        for from in (0..=to).rev() {
            let Some(cost) = caption_cost(&words, &voices, from, to) else {
                break;
            };
            let total = best[from].0 + cost;
            if total < found.0 {
                found = (total, from);
            }
        }
        best.push(found);
    }
    let mut cuts = Vec::new();
    let mut at = words.len();
    while at > 0 {
        let from = best[at].1;
        cuts.push((from, at - 1));
        at = from;
    }
    cuts.into_iter()
        .rev()
        .map(|(from, to)| {
            let last = words[to].end_ms;
            Caption {
                id: new_id(),
                start_ms: words[from].start_ms,
                end_ms: end_of(&words, from, to).min(length_ms.max(last)),
                words: words[from..=to].to_vec(),
                speaker_id: None,
                style_id: None,
                notes: None,
                ai_generated: true,
                last_edited_at: now_ms,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `ms` per word, with a pause of `gap` after each word ending in «|».
    fn cut(text: &str, ms: i64, gap: i64, turns: &[SpeakerTurn]) -> Vec<Caption> {
        let mut at = 0;
        let words = text
            .split_whitespace()
            .map(|t| {
                let w = Word::new(t.trim_end_matches('|'), at, at + ms, 90.0);
                at += ms + if t.ends_with('|') { gap } else { 0 };
                w
            })
            .collect();
        let mut n = 0;
        captionize(words, turns, at + 60_000, 0, || {
            n += 1;
            format!("c{n}")
        })
    }

    fn texts(c: &[Caption]) -> Vec<String> {
        c.iter().map(Caption::text).collect()
    }

    #[test]
    fn nothing_gives_nothing() {
        assert!(cut("", 100, 0, &[]).is_empty());
    }

    #[test]
    fn sentences_stay_whole() {
        let c = cut(
            "And the energy authority is the key player when it comes to advising the government. \
             We issue permits for energy, minerals and water.",
            300,
            0,
            &[],
        );
        let t = texts(&c);
        assert!(t.iter().any(|t| t.ends_with("the government.")), "{t:?}");
        assert!(t.iter().any(|t| t.starts_with("We issue")), "{t:?}");
        for t in &t {
            let last = t.split(' ').next_back().unwrap();
            assert!(!["the", "to", "when", "for", "and"].contains(&last), "{t}");
        }
    }

    #[test]
    fn limits_hold_and_no_word_is_lost() {
        let text = "ord som bare fortsetter og fortsetter uten noen gang å stoppe ".repeat(40);
        let c = cut(&text, 350, 0, &[]);
        assert_eq!(texts(&c).join(" "), text.trim());
        for x in &c {
            assert!(x.text().chars().count() <= MAX_CHARS);
            assert!(x.end_ms - x.start_ms <= MAX_MS);
        }
        assert!(c.windows(2).all(|w| w[0].end_ms <= w[1].start_ms));
    }

    #[test]
    fn a_long_pause_ends_the_caption() {
        let c = cut("Vi begynner her|  og så går vi videre", 300, 3000, &[]);
        assert_eq!(texts(&c), ["Vi begynner her", "og så går vi videre"]);
    }

    #[test]
    fn two_voices_do_not_share_a_caption() {
        let turn = |a, b, s: &str| SpeakerTurn {
            start_ms: a,
            end_ms: b,
            speaker: s.into(),
        };
        // The turn is one word late.
        let turns = [turn(0, 1800, "A"), turn(1800, 9000, "B")];
        let c = cut(
            "what brings you here today all good questions from you",
            300,
            0,
            &turns,
        );
        assert_eq!(c[0].text(), "what brings you here today all");
        let c = cut(
            "What brings you here today? All good questions from you.",
            300,
            0,
            &turns,
        );
        assert_eq!(c[0].text(), "What brings you here today?");
    }

    #[test]
    fn a_short_answer_stays_long_enough_to_read() {
        let c = cut("Ja.| Det tror jeg er riktig.", 300, 2000, &[]);
        assert_eq!(c[0].text(), "Ja.");
        assert_eq!(c[0].end_ms - c[0].start_ms, MIN_MS);
        // … but never into the next one, and never past the end of the recording.
        let c = cut("Ja.| Nei.", 300, 200, &[]);
        assert!(c.windows(2).all(|w| w[0].end_ms <= w[1].start_ms));
    }
}
