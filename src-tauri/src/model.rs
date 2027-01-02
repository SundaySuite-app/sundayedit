//! Core caption domain model.
//!
//! All operations on Project/Caption/Word live in `services::operations`
//! and are PURE FUNCTIONS — they take a state and return a new state,
//! never mutate in place. This makes undo trivial (keep the previous
//! state) and the model easy to reason about.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

// ── Word ────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/Word.ts")]
pub struct Word {
    pub text: String,
    // i64 in Rust, but Tauri serializes it as a JSON number — tell ts-rs to
    // emit `number` (not `bigint`) so the wire format and the type agree.
    #[ts(type = "number")]
    pub start_ms: i64,
    #[ts(type = "number")]
    pub end_ms: i64,
    /// 0–100 normalized confidence from ASR.
    pub confidence: f32,
    /// User has changed this word from the ASR output.
    pub edited: bool,
    /// User has confirmed — do not surface as uncertain even if confidence is low.
    pub locked: bool,
    /// The question this word belongs to, if the AI was unsure of it. On the word so the link
    /// survives splitting, merging and moving captions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub place_id: Option<String>,
    /// The question about words that may be missing just before this word.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gap_id: Option<String>,
}

impl Word {
    pub fn new(text: impl Into<String>, start_ms: i64, end_ms: i64, confidence: f32) -> Self {
        Self {
            text: text.into(),
            start_ms,
            end_ms,
            confidence,
            edited: false,
            locked: false,
            place_id: None,
            gap_id: None,
        }
    }
}

// ── Caption ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/Caption.ts")]
pub struct Caption {
    pub id: String,
    #[ts(type = "number")]
    pub start_ms: i64,
    #[ts(type = "number")]
    pub end_ms: i64,
    pub words: Vec<Word>,
    pub speaker_id: Option<String>,
    pub style_id: Option<String>,
    pub notes: Option<String>,
    pub ai_generated: bool,
    #[ts(type = "number")]
    pub last_edited_at: i64,
}

impl Caption {
    /// The rendered text — derived from words on read. Kept here for
    /// convenience but never persisted as a separate field; words are
    /// the source of truth.
    pub fn text(&self) -> String {
        self.words
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

// ── Speaker ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/Speaker.ts")]
pub struct Speaker {
    pub id: String,
    pub display_name: String,
    pub color_hex: Option<String>,
}

// ── GlossaryTerm ────────────────────────────────────────────────────────────

/// A glossary entry in files from the old app. New word lists live in the library.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GlossaryTerm {
    pub id: String,
    /// Canonical form — what we want in the final output.
    pub term: String,
    /// Likely misrecognitions to auto-correct to `term`.
    pub aliases: Vec<String>,
    pub definition: Option<String>,
    pub pronunciation_hint: Option<String>,
}

// ── Style ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/Style.ts")]
pub struct Style {
    pub id: String,
    pub name: String,
    pub font_family: String,
    pub font_size_px: i32,
    pub font_weight: i32,
    pub italic: bool,
    pub color_fg: String, // hex
    pub outline_color: String,
    pub outline_width_px: i32,
    pub shadow_color: String,
    pub shadow_offset_x: i32,
    pub shadow_offset_y: i32,
    pub shadow_blur: i32,
    pub background_color: Option<String>,
    pub background_padding_px: i32,
    pub background_radius_px: i32,
    pub align_h: String, // "left" | "center" | "right"
    pub align_v: String, // "top" | "middle" | "bottom"
    pub anchor: String,  // 9-grid: "tl","tc","tr","ml","mc","mr","bl","bc","br"
    pub max_width_pct: f32,
    pub line_spacing: f32,
    pub letter_spacing: f32,
    pub animation: Option<AnimationSpec>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/AnimationSpec.ts")]
pub struct AnimationSpec {
    /// "fade" | "slide_left" | "slide_right" | "slide_up" | "slide_down" |
    /// "karaoke" | "popup" | "none"
    pub kind: String,
    pub duration_ms: i32,
    pub per_word_delay_ms: i32,
}

/// The box behind the text: readable on any picture, so it is what everyone starts with.
impl Default for Style {
    fn default() -> Self {
        Self {
            id: "look:box".into(),
            name: "Box".into(),
            // On every Mac and every Windows machine, so the video looks the same on both.
            font_family: "Arial".into(),
            font_size_px: 52,
            font_weight: 700,
            italic: false,
            color_fg: "#FFFFFF".into(),
            outline_color: "#000000".into(),
            outline_width_px: 0,
            shadow_color: "#000000".into(),
            shadow_offset_x: 0,
            shadow_offset_y: 0,
            shadow_blur: 0,
            background_color: Some("#000000BF".into()),
            background_padding_px: 14,
            background_radius_px: 0,
            align_h: "center".into(),
            align_v: "bottom".into(),
            anchor: "bc".into(),
            max_width_pct: 80.0,
            line_spacing: 1.1,
            letter_spacing: 0.0,
            animation: None,
        }
    }
}

impl Style {
    /// The four looks to choose from. The first is the default.
    pub fn looks() -> Vec<Self> {
        let look = |id: &str, name: &str, f: fn(&mut Self)| {
            let mut s = Self {
                id: format!("look:{id}"),
                name: name.into(),
                ..Self::default()
            };
            f(&mut s);
            s
        };
        vec![
            Self::default(),
            look("shadow", "Shadow", |s| {
                s.background_color = None;
                s.outline_width_px = 2;
                s.shadow_offset_y = 3;
            }),
            look("teletext", "Teletext", |s| {
                s.color_fg = "#FFFF66".into();
                s.background_color = Some("#000000".into());
                s.font_weight = 400;
            }),
            look("large", "Large and clear", |s| {
                s.background_color = None;
                s.font_size_px = 76;
                s.outline_width_px = 5;
            }),
        ]
    }
}

// ── ExportConfig ─────────────────────────────────────────────────────────────

/// How the captions look beyond the style itself.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/ExportConfig.ts")]
pub struct ExportConfig {
    /// Light up the word being said. Older files stored this as a `karaoke` object.
    #[serde(default, alias = "karaoke", deserialize_with = "on_or_options")]
    pub highlight_word: bool,
    /// Give each speaker's captions their own colour.
    #[serde(default)]
    pub speaker_colors: bool,
}

fn on_or_options<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(v.as_bool()
        .or_else(|| v.get("enabled").and_then(serde_json::Value::as_bool))
        .unwrap_or(false))
}

// ── Question ────────────────────────────────────────────────────────────────

/// What a question is about. Decides the wording and the icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/QuestionKind.ts")]
pub enum QuestionKind {
    Word,
    Name,
    Number,
    Speaker,
    Unclear,
    /// Words may be missing here.
    Missing,
    /// The same thing is spelled in different ways.
    Spelling,
    /// The first listener skipped this. The words are the second listener's.
    Filled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case", tag = "state", content = "answer")]
#[ts(export, export_to = "../../src/lib/bindings/QuestionStatus.ts")]
pub enum QuestionStatus {
    Open,
    Skipped,
    Answered(String),
}

/// One question to the user. The AI only asks; the text changes when the user answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/Question.ts")]
pub struct Question {
    pub id: String,
    pub kind: QuestionKind,
    /// The places in the text, as `Word::place_id` / `Word::gap_id`. Empty for speaker questions.
    pub place_ids: Vec<String>,
    /// Set for speaker questions.
    #[serde(default)]
    pub speaker_id: Option<String>,
    /// What the text says now.
    pub text: String,
    pub options: Vec<crate::services::doubt::signals::AnswerOption>,
    /// 0..1: how likely it is that the place is wrong and that it matters.
    pub score: f32,
    /// Sure enough to be worth the user's time. The rest are only marked in the text.
    pub asked: bool,
    pub status: QuestionStatus,
}

// ── Translation ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/Translation.ts")]
pub struct Translation {
    pub language: String,
    pub lines: Vec<TranslatedLine>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/TranslatedLine.ts")]
pub struct TranslatedLine {
    pub caption_id: String,
    /// The original text this was translated from; when the caption changes, the line is stale.
    pub source: String,
    pub text: String,
}

// ── Project ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/Project.ts")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub video_path: String,
    pub video_content_hash: String,
    #[ts(type = "number")]
    pub video_duration_ms: i64,
    pub video_width: i32,
    pub video_height: i32,
    pub video_fps: f32,
    pub audio_wav_path: Option<String>,
    pub language: String,
    pub default_style: Style,
    pub context_description: Option<String>,
    pub captions: Vec<Caption>,
    pub speakers: Vec<Speaker>,
    /// Configurable export pipeline settings (format, burn-in, style).
    #[serde(default)]
    pub export_config: ExportConfig,
    /// What the AI is unsure of, most important first.
    #[serde(default)]
    pub questions: Vec<Question>,
    /// Translated texts, one per language.
    #[serde(default)]
    pub translations: Vec<Translation>,
    /// The word list this recording uses and adds answers to.
    #[serde(default)]
    pub word_list_id: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub updated_at: i64,
}

impl Project {
    /// When the words with an unanswered question are said, first to last.
    pub fn open_places(&self) -> Vec<i64> {
        let open: std::collections::HashSet<&str> = self
            .questions
            .iter()
            .filter(|q| q.asked && q.status == QuestionStatus::Open)
            .flat_map(|q| q.place_ids.iter().map(String::as_str))
            .collect();
        let mut out: Vec<i64> = self
            .captions
            .iter()
            .flat_map(|c| &c.words)
            .filter(|w| {
                [&w.place_id, &w.gap_id]
                    .into_iter()
                    .flatten()
                    .any(|p| open.contains(p.as_str()))
            })
            .map(|w| w.start_ms)
            .collect();
        out.dedup();
        out
    }

    /// How many questions wait for the user.
    pub fn open_questions(&self) -> u32 {
        self.questions
            .iter()
            .filter(|q| q.asked && q.status == QuestionStatus::Open)
            .count() as u32
    }

    /// Validate the invariants documented in `docs/ARCHITECTURE.md`:
    ///   1. Captions never overlap in time
    ///   2. Captions are sorted by start_ms
    ///   3. start < end on every caption
    ///   4. Word ranges within their caption are non-decreasing
    pub fn validate(&self) -> Result<(), String> {
        let mut last_end = i64::MIN;
        for (i, c) in self.captions.iter().enumerate() {
            if c.start_ms >= c.end_ms {
                return Err(format!("caption[{}] has start >= end", i));
            }
            if c.start_ms < last_end {
                return Err(format!(
                    "caption[{}] starts at {} but previous ended at {} — overlap",
                    i, c.start_ms, last_end
                ));
            }
            // words timing
            let mut prev_word_end = c.start_ms;
            for (wi, w) in c.words.iter().enumerate() {
                if w.start_ms < prev_word_end {
                    return Err(format!(
                        "caption[{}].word[{}] starts at {} before previous word end {}",
                        i, wi, w.start_ms, prev_word_end
                    ));
                }
                if w.end_ms <= w.start_ms {
                    return Err(format!("caption[{}].word[{}] has end <= start", i, wi));
                }
                if w.end_ms > c.end_ms {
                    return Err(format!(
                        "caption[{}].word[{}] ends at {} after caption end {}",
                        i, wi, w.end_ms, c.end_ms
                    ));
                }
                prev_word_end = w.end_ms;
            }
            last_end = c.end_ms;
        }
        Ok(())
    }
}

#[cfg(test)]
impl Project {
    /// An empty project for tests.
    pub fn sample() -> Self {
        Self {
            id: "p".into(),
            name: "Test".into(),
            video_path: "/test.mp4".into(),
            video_content_hash: "h".into(),
            video_duration_ms: 60_000,
            video_width: 1920,
            video_height: 1080,
            video_fps: 25.0,
            audio_wav_path: None,
            language: "no".into(),
            default_style: Style::default(),
            context_description: None,
            captions: vec![],
            speakers: vec![],
            export_config: ExportConfig::default(),
            questions: vec![],
            translations: vec![],
            word_list_id: None,
            created_at: 0,
            updated_at: 0,
        }
    }
}
