//! The doubt rules: find uncertain places, score them, and group the ones that repeat.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::text::{Lang, Tok, compare, similarity, sound_key, tokens};
use super::{HeardWord, join};

/// Where a suggested answer comes from. Always shown to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/AnswerSource.ts")]
pub enum AnswerSource {
    /// A listener heard this: the second one, or the first where the second's words were put in.
    Heard,
    /// It is in the user's word list.
    WordList,
    /// It is in what the user wrote about the recording.
    Topic,
}

/// Why a place is in doubt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/DoubtSignal.ts")]
pub enum DoubtSignal {
    Disagree,
    LowConfidence,
    SoundsLikeWordList,
    SpelledTwoWays,
    Number,
    /// The first listener skipped this, and the words are the second listener's.
    Filled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/AnswerOption.ts")]
pub struct AnswerOption {
    /// Empty means «nothing is said here».
    pub text: String,
    pub source: AnswerSource,
}

/// Longest differing stretch, in words, that still counts as a question about a number.
const NUMBER_SPAN: usize = 8;

/// One place in the text. `from == to` means words may be missing before `from`.
#[derive(Debug, Clone, PartialEq)]
pub struct Doubt {
    pub from: usize,
    pub to: usize,
    pub text: String,
    pub options: Vec<AnswerOption>,
    pub signals: Vec<DoubtSignal>,
    /// How likely it is that the place is wrong AND that it matters. 0..1
    pub score: f32,
}

/// The same doubt in one or more places: «Skar → Oscar ×12» is one group.
#[derive(Debug, Clone, PartialEq)]
pub struct DoubtGroup {
    pub places: Vec<Doubt>,
    pub options: Vec<AnswerOption>,
    pub score: f32,
}

pub(crate) fn trim_edges(s: &str) -> String {
    s.trim_matches(|c: char| !c.is_alphanumeric()).to_string()
}

fn capitalised(s: &str) -> bool {
    s.chars().next().is_some_and(char::is_uppercase)
}

pub(crate) fn sentence_start(words: &[HeardWord], i: usize) -> bool {
    i == 0 || words[i - 1].text.ends_with(['.', '!', '?', ':'])
}

/// Small words and fillers. When only these differ, the reader rarely loses anything.
/// «ikke» / «not» are deliberately absent.
fn small_word(s: &str) -> bool {
    matches!(
        s,
        "og" | "å" | "ja" | "jo" | "da" | "så" | "altså" | "at" | "det" | "den" | "er" | "en"
            | "et" | "i" | "på" | "som" | "vi" | "du" | "jeg" | "nå" | "liksom" | "av"
            // English
            | "and" | "so" | "the" | "a" | "an" | "that" | "this" | "you" | "know" | "like"
            | "well" | "right" | "yeah" | "but" | "is" | "are" | "of" | "to" | "in" | "it"
            | "think" | "or" | "as" | "oh" | "okay" | "just" | "there" | "we" | "mean"
            | "have" | "had" | "do" | "did" | "does" | "my" | "me" | "he" | "she" | "they"
            | "them" | "be" | "was" | "were" | "how" | "if" | "with" | "by" | "from" | "about"
            | "will" | "going" | "really" | "actually" | "now" | "some" | "here" | "our" | "your"
            | "their" | "these" | "those" | "which" | "who" | "when" | "because" | "us" | "am"
            | "would" | "maybe" | "quite" | "thanks" | "thank"
            | "what" | "on" | "for" | "sort" | "kind" | "then" | "also" | "very"
    )
}

fn only_small_words(a: &str, b: &str, lang: Lang) -> bool {
    tokens(a.split_whitespace(), lang)
        .iter()
        .chain(&tokens(b.split_whitespace(), lang))
        .all(|t| small_word(&t.s))
}

/// Marks a place where the listeners agree on the word but spell it differently.
const SPELLING_ONLY: f32 = -1.0;

/// Scored so a place that was filled in is marked in the text, and never asked about: a recording
/// can have dozens of them.
const FILLED: f32 = 0.3;

/// Every uncertain place in `main`, in text order, scored.
pub fn find(
    main: &[HeardWord],
    other: &[HeardWord],
    word_list: &[String],
    lang: Lang,
) -> Vec<Doubt> {
    find_filled(main, &[], other, word_list, lang)
}

/// As `find`, for a text where the word ranges `put_in` are the other listener's words
/// (`gaps::fill`). Each of them is one doubt, whose only suggestion is that nothing is said
/// there. The rules look at the first listener's own words, as they were tuned to.
pub fn find_filled(
    main: &[HeardWord],
    put_in: &[(usize, usize)],
    other: &[HeardWord],
    word_list: &[String],
    lang: Lang,
) -> Vec<Doubt> {
    let a = tokens(main.iter().map(|w| w.text.as_str()), lang);
    let b = tokens(other.iter().map(|w| w.text.as_str()), lang);
    let mut out: Vec<Doubt> = Vec::new();
    disagreements(main, other, &a, &b, &mut out);
    low_confidence(main, put_in, &mut out);
    from_word_list(main, word_list, &mut out);
    // If both listeners heard the same ordinary word, and confidently, «large» is hardly «Charge».
    let disagreed: Vec<(usize, usize)> = out
        .iter()
        .filter(|t| t.signals.contains(&DoubtSignal::Disagree))
        .map(|t| (t.from, t.to))
        .collect();
    out.retain(|t| {
        let span = &main[t.from..t.to];
        let ordinary = span
            .iter()
            .all(|w| w.text.chars().next().is_some_and(char::is_lowercase));
        !(t.signals.contains(&DoubtSignal::SoundsLikeWordList)
            && t.to == t.from + 1
            && ordinary
            && span.iter().all(|w| w.p > 0.6)
            && !disagreed.iter().any(|u| u.0 < t.to && t.from < u.1))
    });
    spelled_two_ways(main, &mut out);
    out.retain(|d| {
        !put_in.iter().any(|&(from, to)| {
            if d.from == d.to {
                from < d.from && d.from < to
            } else {
                d.from < to && from < d.to
            }
        })
    });
    let mut out = merge_overlapping(main, out);
    for t in &mut out {
        t.score = score(main, t, lang);
        // A name already written exactly as in the word list is confirmed.
        if word_list
            .iter()
            .any(|w| w.to_lowercase() == t.text.to_lowercase())
        {
            t.score = t.score.min(0.1);
        }
    }
    out.extend(put_in.iter().map(|&(from, to)| Doubt {
        from,
        to,
        text: trim_edges(&join(&main[from..to])),
        options: vec![AnswerOption {
            text: String::new(),
            source: AnswerSource::Heard,
        }],
        signals: vec![DoubtSignal::Filled],
        score: FILLED,
    }));
    out.sort_by_key(|d| (d.from, d.to));
    out
}

fn disagreements(
    main: &[HeardWord],
    other: &[HeardWord],
    a: &[Tok],
    b: &[Tok],
    out: &mut Vec<Doubt>,
) {
    for u in compare(a, b).diffs {
        let ta: Vec<&str> = a[u.a.0..u.a.1].iter().map(|t| t.s.as_str()).collect();
        let tb: Vec<&str> = b[u.b.0..u.b.1].iter().map(|t| t.s.as_str()).collect();
        let (from, to) = if u.a.0 == u.a.1 {
            let i = a.get(u.a.0).map_or(main.len(), |t| t.from);
            (i, i)
        } else {
            (a[u.a.0].from, a[u.a.1 - 1].to)
        };
        let heard = if u.b.0 == u.b.1 {
            String::new()
        } else {
            trim_edges(&join(&other[b[u.b.0].from..b[u.b.1 - 1].to]))
        };
        let name = (from..to).any(|i| !sentence_start(main, i) && capitalised(&main[i].text));
        // «menighets rådet» / «menighetsrådet», «organisation» / «organization» are only
        // spelling. Names that sound alike are worth asking about.
        let spelling = ta.concat() == tb.concat()
            || (sound_key(&ta.concat()) == sound_key(&tb.concat()) && !name);
        let mut signals = vec![DoubtSignal::Disagree];
        let digits = |v: &[&str]| v.iter().any(|s| s.chars().any(|c| c.is_ascii_digit()));
        // «one thing» inside a whole missing sentence is not a question about a number.
        let short = ta.len().max(tb.len()) <= NUMBER_SPAN;
        if short && (digits(&ta) || digits(&tb)) {
            signals.push(DoubtSignal::Number);
        }
        out.push(Doubt {
            from,
            to,
            text: trim_edges(&join(&main[from..to])),
            options: vec![AnswerOption {
                text: heard,
                source: AnswerSource::Heard,
            }],
            signals,
            score: if spelling { SPELLING_ONLY } else { 0.0 },
        });
    }
}

/// The threshold follows the recording: the least certain words in this particular text. Words
/// put in from the other listener are left out: it says how sure it is on another scale.
fn low_confidence(main: &[HeardWord], put_in: &[(usize, usize)], out: &mut Vec<Doubt>) {
    let own = |i: usize| !put_in.iter().any(|&(from, to)| (from..to).contains(&i));
    let mut p: Vec<f32> = main
        .iter()
        .enumerate()
        .filter(|(i, _)| own(*i))
        .map(|(_, w)| w.p)
        .collect();
    p.sort_by(f32::total_cmp);
    let limit = p.get(p.len() * 6 / 100).copied().unwrap_or(0.0).min(0.6);
    for (i, w) in main.iter().enumerate() {
        let s = trim_edges(&w.text);
        if w.p < limit && own(i) && !s.is_empty() && !small_word(&s.to_lowercase()) {
            out.push(Doubt {
                from: i,
                to: i + 1,
                text: s,
                options: vec![],
                signals: vec![DoubtSignal::LowConfidence],
                score: 0.0,
            });
        }
    }
}

fn from_word_list(main: &[HeardWord], word_list: &[String], out: &mut Vec<Doubt>) {
    for term in word_list {
        let n = term.split_whitespace().count();
        let key = sound_key(term);
        let lower = term.to_lowercase();
        if n == 0 || key.chars().count() < 3 {
            continue;
        }
        // Also one word more: «romer brevet» for «Romerbrevet».
        for len in [n, n + 1] {
            for i in 0..(main.len() + 1).saturating_sub(len) {
                let t = trim_edges(&join(&main[i..i + len]));
                let l = t.to_lowercase();
                let genitive = l.strip_suffix('s').is_some_and(|x| x == lower);
                if l == lower || genitive || l.is_empty() {
                    continue;
                }
                let sounds = similarity(&sound_key(&t), &key);
                let looks = similarity(&l.replace(' ', ""), &lower.replace(' ', ""));
                let needed = if key.chars().count() <= 4 { 0.99 } else { 0.8 };
                // A neighbouring word must improve the match, or it doesn't belong to it.
                let belongs = len == n
                    || [i, i + 1]
                        .iter()
                        .all(|&k| sounds > similarity(&sound_key(&join(&main[k..k + n])), &key));
                if sounds >= needed && looks >= 0.5 && belongs {
                    out.push(Doubt {
                        from: i,
                        to: i + len,
                        text: t,
                        options: vec![AnswerOption {
                            text: term.clone(),
                            source: AnswerSource::WordList,
                        }],
                        signals: vec![DoubtSignal::SoundsLikeWordList],
                        score: 0.0,
                    });
                }
            }
        }
    }
}

/// The same name written two ways in one recording.
fn spelled_two_ways(main: &[HeardWord], out: &mut Vec<Doubt>) {
    let mut names: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, w) in main.iter().enumerate() {
        let s = trim_edges(&w.text);
        if capitalised(&s) && !sentence_start(main, i) && s.chars().count() > 3 {
            names.entry(s).or_default().push(i);
        }
    }
    let mut forms: Vec<_> = names.into_iter().collect();
    forms.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
    for x in 1..forms.len() {
        for y in 0..x {
            let (common, rare) = (&forms[y].0, &forms[x].0);
            let genitive = format!("{common}s") == *rare || format!("{rare}s") == *common;
            if !genitive && sound_key(common) == sound_key(rare) {
                for &i in &forms[x].1 {
                    out.push(Doubt {
                        from: i,
                        to: i + 1,
                        text: rare.clone(),
                        options: vec![AnswerOption {
                            text: common.clone(),
                            source: AnswerSource::Heard,
                        }],
                        signals: vec![DoubtSignal::SpelledTwoWays],
                        score: 0.0,
                    });
                }
                break;
            }
        }
    }
}

fn merge_overlapping(main: &[HeardWord], mut doubts: Vec<Doubt>) -> Vec<Doubt> {
    doubts.sort_by_key(|t| (t.from, t.to));
    let mut out: Vec<Doubt> = Vec::new();
    for n in doubts {
        let Some(s) = out.last_mut().filter(|s| n.from < s.to) else {
            out.push(n);
            continue;
        };
        if (s.from, s.to) == (n.from, n.to) {
            s.options.extend(n.options);
        } else {
            // An option fits only its own range. When the range grows, the options are
            // extended with the words around them.
            let (from, to) = (s.from.min(n.from), s.to.max(n.to));
            let widen = |d: &Doubt| -> Vec<AnswerOption> {
                d.options
                    .iter()
                    .map(|o| AnswerOption {
                        text: [
                            join(&main[from..d.from]),
                            o.text.clone(),
                            join(&main[d.to..to]),
                        ]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" "),
                        source: o.source,
                    })
                    .collect()
            };
            let mut options = widen(s);
            options.extend(widen(&n));
            s.options = options;
            (s.from, s.to) = (from, to);
            s.text = trim_edges(&join(&main[from..to]));
        }
        s.signals.extend(n.signals);
        s.score = s.score.min(n.score);
    }
    for t in &mut out {
        let mut seen = HashSet::from([t.text.to_lowercase()]);
        t.options.retain(|o| seen.insert(o.text.to_lowercase()));
        let mut seen = HashSet::new();
        t.signals.retain(|s| seen.insert(*s));
    }
    out
}

fn score(main: &[HeardWord], t: &Doubt, lang: Lang) -> f32 {
    if t.score < 0.0 {
        return 0.05; // spelling only
    }
    let has = |s| t.signals.contains(&s);
    let p = main[t.from..t.to].iter().map(|w| w.p).fold(1.0, f32::min);
    let mut x: f32 = 0.3 * (1.0 - p);
    if has(DoubtSignal::Disagree) {
        x += 0.45;
    }
    if has(DoubtSignal::SoundsLikeWordList) {
        x += 0.35;
    }
    if has(DoubtSignal::SpelledTwoWays) {
        x += 0.2;
    }
    if has(DoubtSignal::Number) {
        x += 0.1;
    }
    if t.from < t.to && !sentence_start(main, t.from) && t.text.split(' ').any(capitalised) {
        x += 0.1;
    }
    // Marked in the text, but not worth a question.
    let small = if t.options.is_empty() {
        only_small_words(&t.text, "", lang)
    } else {
        t.options
            .iter()
            .all(|o| only_small_words(&t.text, &o.text, lang))
    };
    if small {
        x -= 0.4;
    }
    let longest = t
        .options
        .iter()
        .map(|o| o.text.chars().count())
        .chain([t.text.chars().count()])
        .max()
        .unwrap_or(0);
    if longest <= 3 {
        x -= 0.2;
    }
    let only_removal = t.options.iter().all(|o| o.text.is_empty()) && has(DoubtSignal::Disagree);
    if t.from == t.to || only_removal {
        x -= 0.1;
    }
    x.clamp(0.0, 1.0)
}

/// Repeated cases become one group, most important first.
pub fn group(doubts: Vec<Doubt>) -> Vec<DoubtGroup> {
    let mut groups: Vec<(String, DoubtGroup)> = Vec::new();
    for t in doubts {
        let first = t.options.first().map_or("", |o| o.text.as_str());
        // A name is one question whatever the other listener heard. Other words must have the
        // same suggestion.
        // A gap, or a sentence that was filled in, is its own place: the same words put in
        // twice are still two things to look at.
        let key = if t.text.is_empty() || t.signals.contains(&DoubtSignal::Filled) {
            format!("+{}", t.from)
        } else if capitalised(&t.text) {
            t.text.to_lowercase()
        } else {
            format!("{}|{}", t.text.to_lowercase(), first.to_lowercase())
        };
        if let Some((_, g)) = groups.iter_mut().find(|(k, _)| *k == key) {
            for o in &t.options {
                let l = o.text.to_lowercase();
                if !g.options.iter().any(|x| x.text.to_lowercase() == l) {
                    g.options.push(o.clone());
                }
            }
            // The same mistake in many places matters more — if there is something to choose.
            let more = if t.options.is_empty() { 0.0 } else { 0.05 };
            g.score = g.score.max(t.score) + more;
            g.places.push(t);
        } else {
            groups.push((
                key,
                DoubtGroup {
                    options: t.options.clone(),
                    score: t.score,
                    places: vec![t],
                },
            ));
        }
    }
    let mut out: Vec<DoubtGroup> = groups.into_iter().map(|g| g.1).collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<HeardWord> {
        s.split(' ')
            .enumerate()
            .map(|(i, w)| HeardWord::new(w, i as i64 * 300, i as i64 * 300 + 280, 0.95))
            .collect()
    }

    #[test]
    fn disagreement_suggests_and_repeats_become_one_group() {
        let a = w("i dag skal Skar snakke og så synger Skar til slutt");
        let b = w("i dag skal Oscar snakke og så synger Oscar til slutt");
        let q = group(find(&a, &b, &[], Lang::No));
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].places.len(), 2);
        assert_eq!(q[0].options[0].text, "Oscar");
        assert_eq!(q[0].options[0].source, AnswerSource::Heard);
    }

    #[test]
    fn word_list_suggests_but_not_when_already_right() {
        let l = ["Romerbrevet".to_string()];
        let a = w("vi leser fra romer brevet i dag");
        let t = find(&a, &a, &l, Lang::No);
        assert_eq!(t.len(), 1);
        assert_eq!((t[0].from, t[0].to), (3, 5));
        assert_eq!(t[0].options[0].text, "Romerbrevet");
        let r = w("vi leser fra Romerbrevet, og Romerbrevets forfatter");
        assert!(find(&r, &r, &l, Lang::No).is_empty());
    }

    #[test]
    fn a_term_longer_than_the_recording_is_no_problem() {
        let l = ["Den store lange kirken".to_string(), " ".to_string()];
        assert!(find(&w("hei"), &w("hei"), &l, Lang::No).is_empty());
        assert!(find(&[], &[], &l, Lang::No).is_empty());
    }

    #[test]
    fn a_name_from_the_word_list_is_not_asked_about() {
        let l = ["DTEK".to_string()];
        let t = find(
            &w("vi jobber i DTEK nå"),
            &w("vi jobber i detek nå"),
            &l,
            Lang::No,
        );
        assert!(t.iter().all(|t| t.score <= 0.1));
        let t = find(
            &w("vi jobber i Ditek nå"),
            &w("vi jobber i DTEC nå"),
            &[],
            Lang::No,
        );
        assert!(t[0].score >= 0.4);
    }

    #[test]
    fn spelling_variants_of_ordinary_words_are_not_questions() {
        let t = find(
            &w("en stor organisation her"),
            &w("en stor organization her"),
            &[],
            Lang::No,
        );
        assert!(t.iter().all(|t| t.score < 0.4));
    }

    #[test]
    fn equal_texts_have_no_doubt() {
        let a = w("det kom 14 000 mennesker");
        let b = w("det kom fjorten tusen mennesker");
        assert!(find(&a, &b, &[], Lang::No).is_empty());
    }

    #[test]
    fn a_missing_word_is_a_place_without_length() {
        let t = find(&w("jeg er sikker"), &w("jeg er ikke sikker"), &[], Lang::No);
        assert_eq!((t[0].from, t[0].to), (2, 2));
        assert_eq!(t[0].options[0].text, "ikke");
    }

    #[test]
    fn the_same_words_filled_in_twice_are_two_places() {
        let a = w("ja det er sant ja det er sant nei");
        let q = group(find_filled(&a, &[(0, 4), (4, 8)], &a, &[], Lang::No));
        assert_eq!(q.len(), 2);
        assert!(q.iter().all(|g| g.places.len() == 1 && g.score < 0.4));
        assert_eq!(q[0].options[0].text, "");
    }

    #[test]
    fn a_listener_that_heard_nothing_does_not_crash() {
        assert!(!find(&w("hei på deg"), &[], &[], Lang::No).is_empty());
        let t = find(&[], &w("hei på deg"), &[], Lang::No);
        assert_eq!((t[0].from, t[0].to), (0, 0));
    }

    #[test]
    fn one_inside_a_missing_sentence_is_not_a_number() {
        let w = |s: &str| -> Vec<HeardWord> {
            s.split(' ')
                .map(|w| HeardWord::new(w, 0, 1, 0.95))
                .collect()
        };
        let number = |a: &str, b: &str| {
            find(&w(a), &w(b), &[], Lang::En)
                .iter()
                .any(|d| d.signals.contains(&DoubtSignal::Number))
        };
        assert!(number(
            "we met fifteen people there",
            "we met fifty people there"
        ));
        assert!(!number(
            "thank you so much for coming",
            "thank you because one thing is that we are in events which you can hear so much for coming",
        ));
    }
}
