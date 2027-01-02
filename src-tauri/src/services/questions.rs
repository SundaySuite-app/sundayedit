//! Questions to the user, and what an answer does to the text.
//!
//! The rule this module exists to keep: no word changes unless the user has answered. Building
//! questions only marks words; `answer` is the one function that rewrites them. Every function
//! is pure — project in, new project out — so one answer is one undo step.
//!
//! A sentence the first listener skipped is already in the text when the questions are built
//! (`doubt::gaps`). It is marked like any other doubt, and one answer takes it out again.

use std::collections::HashSet;

use crate::error::{AppError, AppResult};
use crate::model::{Caption, Project, Question, QuestionKind, QuestionStatus, Word};
use crate::services::diarize;
use crate::services::doubt::signals::{
    AnswerOption, AnswerSource, Doubt, DoubtGroup, DoubtSignal, trim_edges,
};

/// Groups scoring at least this are asked about; the rest are only marked. Measured in phase 2:
/// at 0.4, 39 of 55 questions were about a place that really differed from the captions.
pub const ASK_FROM: f32 = 0.4;
/// Longest caption, in characters, before an inserted sentence is split up.
const MAX_CAPTION_CHARS: usize = 84;
/// A voice must have at least this many captions before we ask whose it is.
const MIN_SPEAKER_LINES: usize = 3;

// ── Building ────────────────────────────────────────────────────────────────

/// Turn doubt groups into questions and mark the words they are about. `groups` index the words
/// in reading order, exactly as the first listener wrote them.
pub fn attach(project: &mut Project, groups: &[DoubtGroup], mut new_id: impl FnMut() -> String) {
    let mut words: Vec<&mut Word> = project
        .captions
        .iter_mut()
        .flat_map(|c| c.words.iter_mut())
        .collect();
    for g in groups {
        let id = new_id();
        let mut place_ids = Vec::new();
        for (n, p) in g.places.iter().enumerate() {
            let place = format!("{id}:{n}");
            if p.from == p.to {
                let Some(w) = words.get_mut(p.from).filter(|w| w.gap_id.is_none()) else {
                    continue;
                };
                w.gap_id = Some(place.clone());
            } else {
                let Some(span) = words.get_mut(p.from..p.to) else {
                    continue;
                };
                if span.iter().any(|w| w.place_id.is_some()) {
                    continue; // A stronger question already owns this place.
                }
                for w in span {
                    w.place_id = Some(place.clone());
                }
            }
            place_ids.push(place);
        }
        let Some(first) = g.places.first().filter(|_| !place_ids.is_empty()) else {
            continue;
        };
        let options = options(&first.text, &g.options);
        project.questions.push(Question {
            id,
            kind: kind(first, &options),
            place_ids,
            speaker_id: None,
            text: first.text.clone(),
            options,
            score: g.score,
            asked: g.score >= ASK_FROM,
            status: QuestionStatus::Open,
        });
    }
}

/// Word-list suggestions first, then what the other listener heard, then what the text says now.
fn options(text: &str, found: &[AnswerOption]) -> Vec<AnswerOption> {
    let mut out: Vec<AnswerOption> = Vec::new();
    let mut add = |o: AnswerOption| {
        if !out.iter().any(|x| x.text == o.text) {
            out.push(o);
        }
    };
    for source in [AnswerSource::WordList, AnswerSource::Heard] {
        found
            .iter()
            .filter(|o| o.source == source)
            .take(3)
            .for_each(|o| add(o.clone()));
    }
    add(AnswerOption {
        text: text.to_string(),
        source: AnswerSource::Heard,
    });
    out
}

fn kind(d: &Doubt, options: &[AnswerOption]) -> QuestionKind {
    let has = |s| d.signals.contains(&s);
    let name = |s: &str| {
        s.split_whitespace()
            .all(|w| w.chars().next().is_some_and(char::is_uppercase))
            && !s.is_empty()
    };
    if has(DoubtSignal::Filled) {
        QuestionKind::Filled
    } else if d.from == d.to {
        QuestionKind::Missing
    } else if has(DoubtSignal::Number) {
        QuestionKind::Number
    } else if name(&d.text) && options.iter().all(|o| o.text.is_empty() || name(&o.text)) {
        QuestionKind::Name
    } else if has(DoubtSignal::SpelledTwoWays) {
        QuestionKind::Spelling
    } else if options.len() < 2 {
        QuestionKind::Unclear
    } else {
        QuestionKind::Word
    }
}

/// One question per voice: whose is it? `known` are names from the word list and the topic.
pub fn ask_speakers(project: &mut Project, known: &[String], mut new_id: impl FnMut() -> String) {
    for s in &project.speakers {
        let lines = project
            .captions
            .iter()
            .filter(|c| c.speaker_id.as_deref() == Some(&s.id))
            .count();
        if lines < MIN_SPEAKER_LINES {
            continue;
        }
        project.questions.push(Question {
            id: new_id(),
            kind: QuestionKind::Speaker,
            place_ids: vec![],
            speaker_id: Some(s.id.clone()),
            text: s.display_name.clone(),
            options: known
                .iter()
                .take(4)
                .map(|n| AnswerOption {
                    text: n.clone(),
                    source: AnswerSource::WordList,
                })
                .collect(),
            score: 1.0,
            asked: true,
            status: QuestionStatus::Open,
        });
    }
    // Voices first: the names then help while answering the rest.
    project
        .questions
        .sort_by(|a, b| b.score.total_cmp(&a.score));
}

// ── Answering ───────────────────────────────────────────────────────────────

fn find<'a>(project: &'a Project, id: &str) -> AppResult<&'a Question> {
    project
        .questions
        .iter()
        .find(|q| q.id == id)
        .ok_or_else(|| AppError::NotFound {
            entity: "question",
            id: id.to_string(),
        })
}

/// Apply the user's answer to every place the question is about.
pub fn answer(project: &Project, id: &str, text: &str, now_ms: i64) -> AppResult<Project> {
    let q = find(project, id)?.clone();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut next = project.clone();
    if let Some(speaker) = &q.speaker_id {
        next = name_speaker(&next, speaker, &text, now_ms)?;
    } else {
        for place in &q.place_ids {
            if q.kind == QuestionKind::Missing {
                insert_at(&mut next, place, &text, now_ms)?;
            } else {
                replace_at(&mut next, place, &q.text, &text, now_ms);
            }
        }
    }
    set_status(&mut next, id, QuestionStatus::Answered(text));
    tidy(&mut next);
    next.updated_at = now_ms;
    next.validate().map_err(AppError::Invariant)?;
    Ok(next)
}

/// Leave the text as it is. The place stays marked.
pub fn skip(project: &Project, id: &str, now_ms: i64) -> AppResult<Project> {
    find(project, id)?;
    let mut next = project.clone();
    set_status(&mut next, id, QuestionStatus::Skipped);
    next.updated_at = now_ms;
    Ok(next)
}

fn set_status(p: &mut Project, id: &str, status: QuestionStatus) {
    if let Some(q) = p.questions.iter_mut().find(|q| q.id == id) {
        q.status = status;
    }
}

/// Name a voice. Two voices with the same name are the same person, so they are merged.
pub fn name_speaker(p: &Project, id: &str, name: &str, now_ms: i64) -> AppResult<Project> {
    let same = p
        .speakers
        .iter()
        .find(|s| s.id != id && s.display_name.eq_ignore_ascii_case(name));
    match same {
        Some(other) => diarize::merge_speakers(p, &other.id.clone(), id, now_ms),
        None => diarize::rename_speaker(p, id, name, now_ms),
    }
}

/// Clean up after any change to the text: drop empty captions, and drop questions whose place
/// the user has already fixed or removed by hand.
pub fn tidy(p: &mut Project) {
    p.captions.retain(|c| !c.words.is_empty());
    let mut alive: HashSet<&str> = HashSet::new();
    for w in p.captions.iter().flat_map(|c| &c.words) {
        alive.extend(w.place_id.as_deref());
        alive.extend(w.gap_id.as_deref());
    }
    let speakers: HashSet<&str> = p.speakers.iter().map(|s| s.id.as_str()).collect();
    p.questions.retain(|q| {
        matches!(q.status, QuestionStatus::Answered(_))
            || q.place_ids.iter().any(|id| alive.contains(id.as_str()))
            || q.speaker_id
                .as_deref()
                .is_some_and(|s| speakers.contains(s))
    });
}

/// Give words evenly shared time, by length, over `start..end`. The span must hold at least one
/// millisecond per word.
pub(crate) fn share_time(words: &mut [Word], start: i64, end: i64) {
    let total: i64 = words
        .iter()
        .map(|w| w.text.chars().count() as i64 + 1)
        .sum();
    let n = words.len() as i64;
    let free = (end - start - n).max(0);
    let (mut seen, mut at) = (0, start);
    for (i, w) in words.iter_mut().enumerate() {
        seen += w.text.chars().count() as i64 + 1;
        w.start_ms = at;
        w.end_ms = start + free * seen / total.max(1) + i as i64 + 1;
        at = w.end_ms;
    }
}

fn user_word(text: &str) -> Word {
    let mut w = Word::new(text, 0, 1, 100.0);
    w.edited = true;
    w
}

/// Does the word at `i` start a sentence?
fn starts_sentence(before: Option<&Word>) -> bool {
    before.is_none_or(|w| {
        w.text
            .trim_end_matches(['"', '»', '”', ')'])
            .ends_with(['.', '!', '?'])
    })
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// Swap the words marked `place` for `answer`, keeping the punctuation around them.
fn replace_at(p: &mut Project, place: &str, was: &str, answer: &str, now_ms: i64) {
    let is_here = |w: &Word| w.place_id.as_deref() == Some(place);
    let Some(ci) = p.captions.iter().position(|c| c.words.iter().any(is_here)) else {
        return;
    };
    if answer == was {
        // Confirmed as it stands.
        for w in p.captions.iter_mut().flat_map(|c| &mut c.words) {
            if is_here(w) {
                w.locked = true;
                w.place_id = None;
            }
        }
        return;
    }
    let all: Vec<&Word> = p.captions.iter().flat_map(|c| &c.words).collect();
    let first = all.iter().position(|w| is_here(w)).unwrap_or(0);
    let last = all.iter().rposition(|w| is_here(w)).unwrap_or(first);
    let joined = all[first..=last]
        .iter()
        .map(|w| w.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let core = trim_edges(&joined);
    let (lead, tail) = joined
        .split_once(core.as_str())
        .filter(|_| !core.is_empty())
        .map_or(("", ""), |(a, b)| (a, b));
    let before = first.checked_sub(1).map(|i| all[i]);
    let sentence = starts_sentence(before) && core.starts_with(char::is_uppercase);
    let gap = all[first].gap_id.clone();
    let mut new: Vec<Word> = answer
        .split(' ')
        .filter(|s| !s.is_empty())
        .map(user_word)
        .collect();
    if let Some(w) = new.first_mut() {
        if sentence {
            w.text = capitalise(&w.text);
        }
        w.text.insert_str(0, lead);
        w.gap_id = gap;
    }
    if let Some(w) = new.last_mut() {
        w.text.push_str(tail);
    }

    for (i, c) in p.captions.iter_mut().enumerate() {
        if !c.words.iter().any(is_here) {
            continue;
        }
        let at = c.words.iter().position(is_here).unwrap_or(0);
        let end = c.words.iter().rposition(is_here).unwrap_or(at);
        let (start_ms, end_ms) = (c.words[at].start_ms, c.words[end].end_ms);
        c.words.drain(at..=end);
        if i == ci && !new.is_empty() {
            place_words(c, at, std::mem::take(&mut new), start_ms, end_ms);
        }
        c.last_edited_at = now_ms;
    }
}

/// Put `new` into the caption at `at`, inside `start..end` if it fits, else sharing the whole
/// caption's time.
fn place_words(c: &mut Caption, at: usize, mut new: Vec<Word>, start: i64, end: i64) {
    let n = new.len() as i64;
    let fits = end - start >= n;
    if fits {
        share_time(&mut new, start, end);
    }
    c.words.splice(at..at, new);
    if !fits {
        c.end_ms = c.end_ms.max(c.start_ms + c.words.len() as i64);
        let (a, b) = (c.start_ms, c.end_ms);
        share_time(&mut c.words, a, b);
    }
}

/// Insert missing words before the word marked `place`. An empty answer means nothing is missing.
fn insert_at(p: &mut Project, place: &str, answer: &str, now_ms: i64) -> AppResult<()> {
    let is_here = |w: &Word| w.gap_id.as_deref() == Some(place);
    let Some(ci) = p.captions.iter().position(|c| c.words.iter().any(is_here)) else {
        return Ok(());
    };
    let previous_end = ci.checked_sub(1).map_or(0, |i| p.captions[i].end_ms);
    let c = &mut p.captions[ci];
    let at = c.words.iter().position(is_here).unwrap_or(0);
    c.words[at].gap_id = None;
    let new: Vec<Word> = answer
        .split(' ')
        .filter(|s| !s.is_empty())
        .map(user_word)
        .collect();
    if new.is_empty() {
        return Ok(());
    }
    let anchor = c.words[at].start_ms;
    // About as long as it takes to say it, as far back as there is room.
    let wanted = anchor - 60 * answer.chars().count() as i64;
    let start = if at == 0 {
        let s = wanted.max(previous_end);
        c.start_ms = c.start_ms.min(s);
        s
    } else {
        wanted.max(c.words[at - 1].end_ms)
    };
    let n = new.len() as i64;
    if anchor - start >= 40 * n {
        place_words(c, at, new, start, anchor);
    } else {
        // No room: share the caption's time between all its words.
        c.words.splice(at..at, new);
        let n = c.words.len() as i64;
        if c.end_ms - c.start_ms < n {
            return Err(AppError::Validation("no room for the missing words".into()));
        }
        let (a, b) = (c.start_ms, c.end_ms);
        share_time(&mut c.words, a, b);
    }
    c.last_edited_at = now_ms;
    split_long(p, ci);
    Ok(())
}

/// Split a caption in halves, at the word nearest the middle, until each part is readable.
fn split_long(p: &mut Project, ci: usize) {
    let c = &p.captions[ci];
    let chars = c.text().chars().count();
    if chars <= MAX_CAPTION_CHARS || c.words.len() < 2 {
        return;
    }
    let (mut seen, mut at) = (0, 1);
    for (i, w) in c.words.iter().enumerate() {
        seen += w.text.chars().count() + 1;
        if seen >= chars / 2 {
            at = (i + 1).clamp(1, c.words.len() - 1);
            break;
        }
    }
    let mut right = c.clone();
    right.id = uuid::Uuid::now_v7().to_string();
    right.words = right.words.split_off(at);
    right.start_ms = right.words[0].start_ms;
    let left = &mut p.captions[ci];
    left.words.truncate(at);
    left.end_ms = right.start_ms;
    p.captions.insert(ci + 1, right);
    split_long(p, ci + 1);
    split_long(p, ci);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Speaker;
    use crate::services::doubt::{HeardWord, signals, text::Lang};

    fn caption(id: &str, start: i64, text: &str) -> Caption {
        let words: Vec<Word> = text
            .split(' ')
            .enumerate()
            .map(|(i, w)| {
                let s = start + i as i64 * 400;
                Word::new(w, s, s + 300, 90.0)
            })
            .collect();
        Caption {
            id: id.into(),
            start_ms: start,
            end_ms: words.last().unwrap().end_ms,
            words,
            speaker_id: None,
            style_id: None,
            notes: None,
            ai_generated: true,
            last_edited_at: 0,
        }
    }

    fn texts(p: &Project) -> Vec<String> {
        p.captions.iter().map(Caption::text).collect()
    }

    /// The whole path: two listeners → doubts → questions on captions.
    fn asked(captions: &[&str], other: &str, list: &[&str]) -> Project {
        let mut p = Project::sample();
        p.captions = captions
            .iter()
            .enumerate()
            .map(|(i, t)| caption(&format!("c{i}"), i as i64 * 10_000, t))
            .collect();
        let main: Vec<HeardWord> = p
            .captions
            .iter()
            .flat_map(|c| &c.words)
            .map(|w| HeardWord::new(w.text.clone(), w.start_ms, w.end_ms, 0.95))
            .collect();
        let other: Vec<HeardWord> = other
            .split(' ')
            .map(|w| HeardWord::new(w, 0, 1, 0.95))
            .collect();
        let list: Vec<String> = list.iter().map(|s| s.to_string()).collect();
        let groups = signals::group(signals::find(&main, &other, &list, Lang::No));
        let mut n = 0;
        attach(&mut p, &groups, || {
            n += 1;
            format!("q{n}")
        });
        p
    }

    #[test]
    fn asking_never_changes_a_word() {
        let lines = [
            "Paulus kaller det kerigma, selve budskapet.",
            "Takk til Skar.",
        ];
        let p = asked(
            &lines,
            "Paulus kaller det karisma selve budskapet. Takk til Oscar.",
            &["kerygma"],
        );
        assert!(!p.questions.is_empty());
        assert_eq!(texts(&p), lines);
        assert!(p.captions.iter().flat_map(|c| &c.words).all(|w| !w.edited));
        let skipped = p
            .questions
            .iter()
            .fold(p.clone(), |p, q| skip(&p, &q.id, 1).unwrap());
        assert_eq!(texts(&skipped), lines);
        assert!(
            skipped.captions[0]
                .words
                .iter()
                .any(|w| w.place_id.is_some())
        );
    }

    #[test]
    fn an_answer_keeps_punctuation_and_fixes_every_place() {
        let p = asked(
            &["Det er kerigma, sier han.", "Og kerigma! Bare det."],
            "Det er karisma sier han. Og karisma bare det.",
            &["kerygma"],
        );
        let q = p.questions.iter().find(|q| q.text == "kerigma").unwrap();
        assert_eq!(q.place_ids.len(), 2);
        assert_eq!(q.options[0].text, "kerygma");
        assert_eq!(q.options.last().unwrap().text, "kerigma");
        let r = answer(&p, &q.id, "kerygma", 1).unwrap();
        assert_eq!(
            texts(&r),
            ["Det er kerygma, sier han.", "Og kerygma! Bare det."]
        );
        let q = r.questions.iter().find(|x| x.id == q.id).unwrap();
        assert_eq!(q.status, QuestionStatus::Answered("kerygma".into()));
    }

    #[test]
    fn confirming_the_text_locks_it() {
        let p = asked(&["Jeg bor på Grorud nå"], "Jeg bor på Grønland nå", &[]);
        let q = p.questions[0].clone();
        let r = answer(&p, &q.id, &q.text, 1).unwrap();
        assert_eq!(texts(&r), ["Jeg bor på Grorud nå"]);
        let w = &r.captions[0].words[3];
        assert!(w.locked && !w.edited && w.place_id.is_none());
    }

    #[test]
    fn an_answer_can_be_longer_shorter_or_nothing() {
        let p = asked(&["Vi sang en salme sammen"], "Vi sang en salve sammen", &[]);
        let id = p.questions[0].id.clone();
        for (a, want) in [
            (
                "veldig gammel salme",
                "Vi sang en veldig gammel salme sammen",
            ),
            ("", "Vi sang en sammen"),
        ] {
            let r = answer(&p, &id, a, 1).unwrap();
            assert_eq!(texts(&r), [want]);
            r.validate().unwrap();
        }
    }

    #[test]
    fn a_place_across_two_captions_goes_in_the_first() {
        let mut p = Project::sample();
        p.captions = vec![
            caption("a", 0, "vi leser fra romer"),
            caption("b", 5000, "brevet åtte"),
        ];
        p.captions[0].words[3].place_id = Some("q:0".into());
        p.captions[1].words[0].place_id = Some("q:0".into());
        p.questions = vec![Question {
            id: "q".into(),
            kind: QuestionKind::Word,
            place_ids: vec!["q:0".into()],
            speaker_id: None,
            text: "romer brevet".into(),
            options: vec![],
            score: 1.0,
            asked: true,
            status: QuestionStatus::Open,
        }];
        let r = answer(&p, "q", "Romerbrevet", 1).unwrap();
        assert_eq!(texts(&r), ["vi leser fra Romerbrevet", "åtte"]);
    }

    #[test]
    fn missing_words_are_put_in_and_long_ones_split() {
        let p = asked(
            &["Vi møttes her", "og da kom han"],
            "Vi møttes her i går kveld og da kom han",
            &[],
        );
        let q = p
            .questions
            .iter()
            .find(|q| q.kind == QuestionKind::Missing)
            .unwrap();
        let r = answer(&p, &q.id, "i går kveld", 1).unwrap();
        assert_eq!(
            texts(&r).join(" "),
            "Vi møttes her i går kveld og da kom han"
        );
        r.validate().unwrap();
        let long = ["noe"; 40].join(" ");
        let r = answer(&p, &q.id, &long, 1).unwrap();
        assert!(r.captions.iter().all(|c| c.text().chars().count() <= 84));
        r.validate().unwrap();
        let none = answer(&p, &q.id, "", 1).unwrap();
        assert_eq!(texts(&none), texts(&p));
    }

    #[test]
    fn naming_two_voices_the_same_merges_them() {
        let mut p = Project::sample();
        let s = |id: &str| Speaker {
            id: id.into(),
            display_name: format!("Taler {id}"),
            color_hex: None,
        };
        p.speakers = vec![s("1"), s("2")];
        p.captions = (0..6)
            .map(|i| {
                let mut c = caption(&format!("c{i}"), i * 5000, "hei på deg");
                c.speaker_id = Some(if i % 2 == 0 { "1" } else { "2" }.into());
                c
            })
            .collect();
        let mut n = 0;
        ask_speakers(&mut p, &["Tore Bakke".into()], || {
            n += 1;
            format!("s{n}")
        });
        assert_eq!(p.questions.len(), 2);
        let r = answer(&p, "s1", "Tore Bakke", 1).unwrap();
        let r = answer(&r, "s2", "tore bakke", 2).unwrap();
        assert_eq!(r.speakers.len(), 1);
        assert!(
            r.captions
                .iter()
                .all(|c| c.speaker_id.as_deref() == Some("1"))
        );
    }

    #[test]
    fn a_place_fixed_by_hand_is_no_longer_a_question() {
        let mut p = asked(&["Jeg bor på Grorud nå"], "Jeg bor på Grønland nå", &[]);
        p.captions[0].words[3] = user_word("Grua");
        tidy(&mut p);
        assert!(p.questions.is_empty());
    }
}
