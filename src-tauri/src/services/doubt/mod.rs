//! Finding the places where the transcript is probably wrong.
//!
//! Two independent models listen to the same audio. Where they disagree, where the first one
//! was unsure, and where a word sounds like something in the user's word list, there is doubt.
//! Everything here is pure. Doubt becomes a question (`services::questions`) or a mark in the
//! editor, never an edit. The one exception is `gaps`: a sentence the first listener skipped is
//! put in from the second, and marked. None of the first listener's own words change.
//!
//!   - `text`    — normalisation, alignment, phonetic keys
//!   - `signals` — the rules, their scores, and grouping of repeated cases
//!   - `gaps`    — filling what the first listener left out
//!
//! The rules and weights were frozen before they were measured on untouched recordings; see
//! `docs/CALIBRATION.md`.

pub mod gaps;
pub mod signals;
pub mod text;

use serde::{Deserialize, Serialize};

/// One word as a listener heard it. `p` is the raw probability 0..1 — not the stretched 0..100
/// confidence the editor shows — because the doubt rules were tuned on raw values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeardWord {
    pub text: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub p: f32,
}

impl HeardWord {
    pub fn new(text: impl Into<String>, start_ms: i64, end_ms: i64, p: f32) -> Self {
        Self {
            text: text.into(),
            start_ms,
            end_ms,
            p,
        }
    }
}

/// Join words the way the caption renderer does.
pub fn join(words: &[HeardWord]) -> String {
    words
        .iter()
        .map(|w| w.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}
