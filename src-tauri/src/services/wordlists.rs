//! Word lists: names and terms the user has confirmed, and what they are often heard as.
//!
//! An answer becomes a suggestion. Only when the user confirms it does the app start correcting
//! the misheard spelling by itself, and stop asking about the word.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::services::doubt::HeardWord;
use crate::services::doubt::signals::trim_edges;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/WordList.ts")]
pub struct WordList {
    pub id: String,
    pub name: String,
    pub terms: Vec<Term>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/Term.ts")]
pub struct Term {
    pub id: String,
    /// How it is written.
    pub term: String,
    /// What it is often heard as.
    pub aliases: Vec<String>,
    /// Confirmed terms are corrected without asking.
    pub confirmed: bool,
    /// Recordings it has been used in.
    pub used: u32,
}

/// Add an answer to the terms: a new suggestion, or one more misspelling of a known word.
/// Returns the term that changed.
pub fn remember(terms: &mut Vec<Term>, answer: &str, heard: &str, id: String) -> Option<Term> {
    let answer = trim_edges(answer);
    let heard = trim_edges(heard);
    if answer.is_empty() || answer.chars().all(|c| c.is_ascii_digit() || c == ' ') {
        return None;
    }
    let i = match terms
        .iter()
        .position(|t| t.term.to_lowercase() == answer.to_lowercase())
    {
        Some(i) => i,
        None => {
            terms.push(Term {
                id,
                term: answer.clone(),
                aliases: vec![],
                confirmed: false,
                used: 1,
            });
            terms.len() - 1
        }
    };
    let t = &mut terms[i];
    if !heard.is_empty() && heard != t.term && !t.aliases.contains(&heard) {
        // A confirmed term must not start correcting a new spelling on its own.
        t.confirmed = false;
        t.aliases.push(heard);
    }
    Some(t.clone())
}

fn key(s: &str) -> String {
    trim_edges(s).to_lowercase()
}

/// Write confirmed terms the way the user wants them. Returns the indexes of words that are now
/// settled — corrected, or already right — so nobody asks about them again.
pub fn correct(words: &mut Vec<HeardWord>, terms: &[Term]) -> Corrected {
    // (words to look for, how it is written), longest first.
    let mut look: Vec<(Vec<String>, &str)> = terms
        .iter()
        .filter(|t| t.confirmed)
        .flat_map(|t| {
            std::iter::once(&t.term)
                .chain(&t.aliases)
                .map(|a| (a.split_whitespace().map(key).collect(), t.term.as_str()))
        })
        .filter(|(w, _): &(Vec<String>, _)| !w.is_empty())
        .collect();
    look.sort_by_key(|(w, _)| std::cmp::Reverse(w.len()));
    let keys: Vec<String> = words.iter().map(|w| key(&w.text)).collect();
    let old = std::mem::take(words);
    let mut done = Corrected::default();
    let mut i = 0;
    while i < old.len() {
        let hit = look.iter().find(|(w, _)| keys[i..].starts_with(w));
        let Some((w, term)) = hit else {
            words.push(old[i].clone());
            i += 1;
            continue;
        };
        let span = &old[i..i + w.len()];
        let text = span
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let core = trim_edges(&text);
        let first = words.len();
        // Same letters, other capitals («Nåde» at the start of a sentence) is left alone.
        if core.to_lowercase() == term.to_lowercase() && !term.chars().any(char::is_uppercase)
            || core == **term
        {
            words.extend_from_slice(span);
        } else {
            let whole = text.replacen(core.as_str(), term, 1);
            let parts: Vec<&str> = whole.split_whitespace().collect();
            let (a, b) = (span[0].start_ms, span[span.len() - 1].end_ms);
            let n = parts.len() as i64;
            for (k, part) in parts.iter().enumerate() {
                let k = k as i64;
                words.push(HeardWord::new(
                    *part,
                    a + (b - a) * k / n,
                    a + (b - a) * (k + 1) / n,
                    1.0,
                ));
            }
            done.changed.extend(first..words.len());
        }
        done.settled.extend(first..words.len());
        done.terms.insert(term.to_string());
        i += w.len();
    }
    done
}

#[derive(Debug, Default)]
pub struct Corrected {
    /// Words the app rewrote, because the user has confirmed the rule.
    pub changed: HashSet<usize>,
    /// Words there is no need to ask about.
    pub settled: HashSet<usize>,
    /// Terms found in this recording.
    pub terms: HashSet<String>,
}

/// Names written in running text: two or more capitalised words in a row.
pub fn names_in(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut run: Vec<String> = Vec::new();
    let mut flush = |run: &mut Vec<String>| {
        let name = run.join(" ");
        if run.len() > 1 && !out.contains(&name) {
            out.push(name);
        }
        run.clear();
    };
    for w in text.split_whitespace() {
        let core = trim_edges(w);
        if core.chars().next().is_some_and(char::is_uppercase) {
            run.push(core);
            if w.ends_with([',', '.', ';', ':', '!', '?', ')']) {
                flush(&mut run);
            }
        } else {
            flush(&mut run);
        }
    }
    flush(&mut run);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(s: &str) -> Vec<HeardWord> {
        s.split(' ')
            .enumerate()
            .map(|(i, w)| HeardWord::new(w, i as i64 * 100, i as i64 * 100 + 90, 0.5))
            .collect()
    }

    fn text(w: &[HeardWord]) -> String {
        crate::services::doubt::join(w)
    }

    fn term(t: &str, aliases: &[&str], confirmed: bool) -> Term {
        Term {
            id: t.into(),
            term: t.into(),
            aliases: aliases.iter().map(|s| s.to_string()).collect(),
            confirmed,
            used: 0,
        }
    }

    #[test]
    fn only_confirmed_terms_correct_the_text() {
        let line = "Vi leser romer brevet, og kerigma.";
        let terms = [
            term("Romerbrevet", &["romer brevet"], true),
            term("kerygma", &["kerigma"], false),
        ];
        let mut w = heard(line);
        let done = correct(&mut w, &terms);
        assert_eq!(text(&w), "Vi leser Romerbrevet, og kerigma.");
        assert_eq!(done.changed, HashSet::from([2]));
    }

    #[test]
    fn a_right_spelling_is_settled_but_not_changed() {
        let mut w = heard("Nåde er stort. Tore Bakke sa nåde");
        let done = correct(
            &mut w,
            &[term("nåde", &[], true), term("Tore Bakke", &[], true)],
        );
        assert_eq!(text(&w), "Nåde er stort. Tore Bakke sa nåde");
        assert!(done.changed.is_empty());
        assert_eq!(done.settled, HashSet::from([0, 3, 4, 6]));
    }

    #[test]
    fn one_word_can_become_two() {
        let mut w = heard("med Torebakke, da");
        correct(&mut w, &[term("Tore Bakke", &["torebakke"], true)]);
        assert_eq!(text(&w), "med Tore Bakke, da");
        assert!(w.windows(2).all(|p| p[0].end_ms <= p[1].start_ms));
    }

    #[test]
    fn an_answer_is_a_suggestion_until_confirmed() {
        let mut terms = vec![term("Tore Bakke", &["Thore Bakke"], true)];
        let t = remember(&mut terms, "kerygma,", "kerigma", "x".into()).unwrap();
        assert_eq!((t.term.as_str(), t.confirmed), ("kerygma", false));
        assert_eq!(t.aliases, ["kerigma"]);
        // Same answer, already known misspelling: still confirmed.
        assert!(
            remember(&mut terms, "Tore Bakke", "Thore Bakke", "y".into())
                .unwrap()
                .confirmed
        );
        // A new misspelling needs a new yes.
        assert!(
            !remember(&mut terms, "Tore Bakke", "Tore Bakken", "y".into())
                .unwrap()
                .confirmed
        );
        assert_eq!(terms.len(), 2);
        assert!(remember(&mut terms, "14 000", "40 000", "z".into()).is_none());
    }

    #[test]
    fn names_are_found_in_the_topic() {
        assert_eq!(
            names_in("Preken om nåde. Ingrid Solheim taler, Tore Bakke leder møtet."),
            ["Ingrid Solheim", "Tore Bakke"]
        );
    }
}
