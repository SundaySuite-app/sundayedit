//! Filling what the first listener left out.
//!
//! NB-Whisper skips whole sentences: on a Norwegian conversation of 13 minutes it wrote 1835
//! words where the other listener wrote 2440. Where the second listener heard at least
//! `MIN_MISSING` words more than the first, its words go into the text. Each such place is
//! marked, so the user can take the words out again in one step. The first listener's own
//! words all stay, exactly as it wrote them.
//!
//! Whisper smears its word times across a sentence it skips: the words before one were up to
//! two seconds late. So around a filled place the first listener's words take the second
//! listener's times, as far out as the two disagree about when.
//!
//! This is the one place where the text is anything but what the first listener wrote before
//! the user has answered. See `docs/CALIBRATION.md` for what it was measured to be worth.

use super::HeardWord;
use super::text::{Diff, Lang, Tok, compare, similarity, tokens};
use crate::services::asr::chunks::tidy_times;

/// How many more words the second listener must have heard. Chosen on the recordings in
/// `docs/CALIBRATION.md`. A shorter gap is left to the doubt rules.
const MIN_MISSING: usize = 6;
/// With more of its own words than this in the place, the first listener did not skip
/// something: the two heard a long stretch differently, and that is a question.
const MAX_OWN: usize = 3;

/// The first listener's text with the long gaps filled from the second. None of its own words
/// are changed or taken out.
pub struct Filled {
    pub words: Vec<HeardWord>,
    /// Where the second listener's words were put in: word ranges in `words`.
    pub places: Vec<(usize, usize)>,
    /// Where each of the first listener's words is now.
    now: Vec<usize>,
}

impl Filled {
    /// Where word `i` of the first listener's text is in the filled text.
    pub fn now(&self, i: usize) -> usize {
        self.now[i]
    }
}

pub fn fill(first: &[HeardWord], second: &[HeardWord], lang: Lang) -> Filled {
    let a = tokens(first.iter().map(|w| w.text.as_str()), lang);
    let b = tokens(second.iter().map(|w| w.text.as_str()), lang);
    let mut words: Vec<HeardWord> = Vec::with_capacity(first.len());
    let mut places = Vec::new();
    let mut puts = Vec::new();
    // Which of the second listener's words each of the first's stands against.
    let mut pair: Vec<Option<usize>> = vec![None; a.len()];
    let mut copied = 0;
    let (mut i, mut j) = (0, 0);
    let diffs = compare(&a, &b).diffs;
    let end = Diff {
        a: (a.len(), a.len()),
        b: (b.len(), b.len()),
    };
    for d in diffs.iter().chain([&end]) {
        // Between two differences the listeners agree, word for word.
        for k in 0..(d.a.0 - i).min(d.b.0 - j) {
            pair[i + k] = Some(j + k);
        }
        (i, j) = (d.a.1, d.b.1);
        let (na, nb) = (d.a.1 - d.a.0, d.b.1 - d.b.0);
        if na == nb {
            for k in 0..na {
                pair[d.a.0 + k] = Some(d.b.0 + k);
            }
        }
        if nb < na + MIN_MISSING || na > MAX_OWN {
            continue;
        }
        // The first listener's own words stay: `before` of them ahead of what is put in.
        let before = split(&a[d.a.0..d.a.1], &b[d.b.0..d.b.1]);
        let (ai, bi, bj) = (d.a.0 + before, d.b.0 + before, d.b.1 - (na - before));
        // A word can be two tokens («it's»). It is never cut in two.
        let at = match (ai.checked_sub(1).map(|i| a[i].to), a.get(ai)) {
            (Some(end), Some(t)) => t.from.max(end),
            (Some(end), None) => end,
            (None, Some(t)) => t.from,
            (None, None) => first.len(),
        };
        let from = b[bi].from.max(bi.checked_sub(1).map_or(0, |i| b[i].to));
        let to = b[bj - 1].to.min(b.get(bj).map_or(second.len(), |t| t.from));
        if at < copied || from >= to {
            continue;
        }
        for k in 0..na {
            let against = if k < before {
                d.b.0 + k
            } else {
                bj + k - before
            };
            pair[d.a.0 + k] = Some(against);
        }
        words.extend_from_slice(&first[copied..at]);
        copied = at;
        places.push((words.len(), words.len() + to - from));
        words.extend_from_slice(&second[from..to]);
        puts.push(Put {
            token: ai,
            start_ms: second[from].start_ms,
            end_ms: second[to - 1].end_ms,
        });
    }
    words.extend_from_slice(&first[copied..]);

    let mut now = Vec::with_capacity(first.len());
    let mut put_in = 0;
    let mut next = places.iter().peekable();
    for i in 0..first.len() {
        while let Some(p) = next.next_if(|p| p.0 == i + put_in) {
            put_in += p.1 - p.0;
        }
        now.push(i + put_in);
    }

    // The words of token `t` of the first listener's text, and when the second listener heard
    // the word it stands against.
    let of = |t: usize| now[a[t].from]..now[a[t].to - 1] + 1;
    let heard =
        |t: usize| pair[t].map(|j| (second[b[j].from].start_ms, second[b[j].to - 1].end_ms));
    for (n, p) in puts.iter().enumerate() {
        let mut limit = p.start_ms;
        let stop = n.checked_sub(1).map_or(0, |before| puts[before].token);
        for t in (stop..p.token).rev() {
            let own = &mut words[of(t)];
            let last = own.len() - 1;
            if own[last].start_ms + ROOM_MS <= limit {
                own[last].end_ms = own[last].end_ms.min(limit);
                break;
            }
            let (s, e) = heard(t).unwrap_or((own[0].start_ms, own[last].end_ms));
            let e = e.min(limit);
            limit = s.min(e - MIN_WORD_MS * own.len() as i64);
            share(own, limit, e);
        }
        let mut limit = p.end_ms;
        let stop = puts.get(n + 1).map_or(a.len(), |p| p.token);
        for t in p.token..stop {
            let own = &mut words[of(t)];
            let last = own.len() - 1;
            if own[0].end_ms - ROOM_MS >= limit {
                own[0].start_ms = own[0].start_ms.max(limit);
                break;
            }
            let (s, e) = heard(t).unwrap_or((own[0].start_ms, own[last].end_ms));
            let s = s.max(limit);
            limit = e.max(s + MIN_WORD_MS * own.len() as i64);
            share(own, s, limit);
        }
    }
    tidy_times(&mut words);
    Filled { words, places, now }
}

/// Where words were put in: before token `token` of the first listener's text, and when the
/// second listener heard them.
struct Put {
    token: usize,
    start_ms: i64,
    end_ms: i64,
}

/// A word that keeps this much of its own time is left where the first listener put it.
const ROOM_MS: i64 = 60;
const MIN_WORD_MS: i64 = 20;

fn share(words: &mut [HeardWord], start: i64, end: i64) {
    let n = words.len() as i64;
    for (k, w) in words.iter_mut().enumerate() {
        let k = k as i64;
        w.start_ms = start + (end - start) * k / n;
        w.end_ms = start + (end - start) * (k + 1) / n;
    }
}

/// How many of the first listener's words in a place belong ahead of the missing ones: the
/// split where its words look most like the words they then stand against.
fn split(own: &[Tok], heard: &[Tok]) -> usize {
    let n = own.len();
    let alike = |x: usize, y: usize| (similarity(&own[x].s, &heard[y].s) * 1000.0) as u32;
    (0..=n)
        .max_by_key(|&k| {
            let ahead: u32 = (0..k).map(|x| alike(x, x)).sum();
            let after: u32 = (k..n).map(|x| alike(x, heard.len() - (n - x))).sum();
            ahead + after
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::super::join;
    use super::super::signals::{Doubt, DoubtSignal, find, find_filled};
    use super::*;

    fn w(s: &str) -> Vec<HeardWord> {
        s.split(' ')
            .enumerate()
            .map(|(i, w)| HeardWord::new(w, i as i64 * 300, i as i64 * 300 + 280, 0.95))
            .collect()
    }

    /// The second listener's words, said while the first heard nothing: between word 3 and 4.
    fn said_in_between(s: &str) -> Vec<HeardWord> {
        s.split(' ')
            .enumerate()
            .map(|(i, w)| HeardWord::new(w, 1300 + i as i64 * 300, 1580 + i as i64 * 300, 0.5))
            .collect()
    }

    const SKIPPED: &str = "Det var en lang og fin kveld.";

    fn second() -> Vec<HeardWord> {
        let mut all = w("Vi møttes i går.");
        all.extend(said_in_between(SKIPPED));
        let mut rest = w("Så dro Skar hjem.");
        for r in &mut rest {
            r.start_ms += 4000;
            r.end_ms += 4000;
        }
        all.extend(rest);
        all
    }

    fn first() -> Vec<HeardWord> {
        let mut all = w("Vi møttes i går. Så dro Oscar hjem.");
        // Whisper let «går.» last until the next word it wrote.
        all[3].end_ms = 4000;
        for r in &mut all[4..] {
            r.start_ms += 2800;
            r.end_ms += 2800;
        }
        all
    }

    #[test]
    fn a_skipped_sentence_is_filled_and_marked() {
        let (a, b) = (first(), second());
        let f = fill(&a, &b, Lang::No);
        assert_eq!(
            join(&f.words),
            format!("Vi møttes i går. {SKIPPED} Så dro Oscar hjem.")
        );
        assert_eq!(f.places, [(4, 11)]);
        assert_eq!((f.now(3), f.now(4), f.now(7)), (3, 11, 14));
        let d = find_filled(&f.words, &f.places, &b, &[], Lang::No);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].signals, [DoubtSignal::Filled]);
        assert_eq!((d[0].from, d[0].to), (4, 11));
        // Taking the words out again is the one suggestion.
        assert_eq!(d[0].options.len(), 1);
        assert_eq!(d[0].options[0].text, "");
        // The name is asked about as before, where it is now.
        let before = find(&a, &b, &[], Lang::No);
        let name = before.iter().find(|d| d.text == "Oscar").unwrap();
        assert_eq!((d[1].from, d[1].to), (13, 14));
        assert_eq!((d[1].text.as_str(), d[1].score), ("Oscar", name.score));
    }

    #[test]
    fn the_filled_words_keep_the_time_they_were_said() {
        let f = fill(&first(), &second(), Lang::No);
        assert_eq!(f.words[3].end_ms, 1300);
        assert_eq!((f.words[4].start_ms, f.words[4].end_ms), (1300, 1580));
        assert!(f.words.windows(2).all(|p| p[0].end_ms <= p[1].start_ms));
        assert!(f.words.iter().all(|w| w.start_ms < w.end_ms));
    }

    #[test]
    fn words_whisper_put_too_late_take_the_second_listeners_times() {
        // Whisper heard «Vi møttes i går.» but spread it over the sentence it skipped.
        let (mut a, b) = (first(), second());
        for (w, start) in a[..4].iter_mut().zip([1500, 2200, 2900, 3400]) {
            (w.start_ms, w.end_ms) = (start, start + 500);
        }
        let f = fill(&a, &b, Lang::No);
        assert_eq!(join(&f.words[..4]), "Vi møttes i går.");
        for (own, heard) in f.words[..11].iter().zip(&b) {
            assert_eq!((own.start_ms, own.end_ms), (heard.start_ms, heard.end_ms));
        }
        // What comes after was on time, and is left alone.
        assert_eq!(f.words[11..], a[4..]);
    }

    #[test]
    fn two_places_in_one_recording() {
        let a = w("Først kom vi fram. Så spiste vi middag. Til slutt sov vi.");
        let b = w(
            "Først kom vi fram. Det var sent og mørkt og kaldt ute. Så spiste vi middag. Alle \
             var slitne etter den lange turen. Til slutt sov vi.",
        );
        let f = fill(&a, &b, Lang::No);
        assert_eq!(join(&f.words), join(&b));
        assert_eq!(f.places, [(4, 12), (16, 23)]);
        assert_eq!((f.now(4), f.now(8)), (12, 23));
        assert!(f.words.windows(2).all(|p| p[0].end_ms <= p[1].start_ms));
    }

    #[test]
    fn a_few_missing_words_are_left_to_the_questions() {
        let a = w("jeg er sikker på det");
        let b = w("jeg er ikke helt sikker på det");
        let f = fill(&a, &b, Lang::No);
        assert_eq!(f.words, a);
        assert!(f.places.is_empty());
    }

    #[test]
    fn the_first_listeners_own_words_are_never_taken_out() {
        // Which of «Sofapraten» and «Sofapratet» is right is for the user to say.
        let a = w("Velkommen til Sofapraten og takk for sist.");
        let b = w(
            "Velkommen til Sofapratet. Dette er den første introen jeg gjør på norsk, og takk \
             for sist.",
        );
        let f = fill(&a, &b, Lang::No);
        assert_eq!(
            join(&f.words),
            "Velkommen til Sofapraten Dette er den første introen jeg gjør på norsk, og \
             takk for sist."
        );
        let d = find_filled(&f.words, &f.places, &b, &[], Lang::No);
        assert_eq!(d[0].text, "Sofapraten");
        assert_eq!(d[0].options[0].text, "Sofapratet");
        assert_eq!(d[1].signals, [DoubtSignal::Filled]);

        // Its own words can also belong after what was skipped.
        let a = w("Takk for sist, no drar vi hjem.");
        let b = w("Takk for sist, det var en veldig fin kveld på alle måter nå drar vi hjem.");
        let f = fill(&a, &b, Lang::No);
        assert_eq!(
            join(&f.words),
            "Takk for sist, det var en veldig fin kveld på alle måter no drar vi hjem."
        );
    }

    #[test]
    fn a_long_stretch_heard_differently_is_not_filled() {
        let a = w("en to tre fire fem og så videre");
        let b = w("a b c d e f g h i j k l m n og så videre");
        assert!(fill(&a, &b, Lang::No).places.is_empty());
    }

    #[test]
    fn how_sure_the_second_listener_is_does_not_move_the_threshold() {
        let rest = "hjem til seg selv og la seg for å sove godt hele natta lang.";
        let mut a = w(&format!("Vi møttes i går. Så dro Oscar {rest}"));
        let mut b = w(&format!("Vi møttes i går. {SKIPPED} Så dro Skar {rest}"));
        // The first listener's least certain words, and a second listener that is less sure
        // of everything than that.
        (a[17].p, a[19].p) = (0.2, 0.3);
        b[4..11].iter_mut().for_each(|w| w.p = 0.1);
        let before = find(&a, &b, &[], Lang::No);
        let f = fill(&a, &b, Lang::No);
        let after = find_filled(&f.words, &f.places, &b, &[], Lang::No);
        let own = |d: &[Doubt]| -> Vec<(String, f32)> {
            d.iter()
                .filter(|d| d.from < d.to && !d.signals.contains(&DoubtSignal::Filled))
                .map(|d| (d.text.clone(), d.score))
                .collect()
        };
        assert_eq!(own(&before).len(), 2);
        assert_eq!(own(&before), own(&after));
    }

    #[test]
    fn one_listener_or_none_fills_nothing() {
        let a = w("hei på deg");
        assert_eq!(fill(&a, &[], Lang::No).words, a);
        assert!(fill(&a, &a, Lang::No).places.is_empty());
        let f = fill(&[], &w("en to tre fire fem seks sju"), Lang::No);
        assert_eq!(f.places, [(0, 7)]);
    }
}
