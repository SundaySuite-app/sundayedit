//! Listening. Two independent models transcribe the same recording; `services::doubt` then
//! compares them.
//!
//!   - `packs`        — the models: download, checksums, where they live
//!   - `chunks`       — cutting the sound at quiet moments, resuming, sane word times
//!   - `first`        — Whisper (Norwegian: NB-Whisper), which writes the text
//!   - `second`       — Pianissimo or Parakeet, which checks it
//!   - `phrase_boost` — making the second listener expect the word list
//!   - `captionize`   — words → readable captions

pub mod captionize;
pub mod chunks;
#[cfg(feature = "whisper")]
pub mod first;
pub mod packs;
#[cfg(onnx)]
pub mod phrase_boost;
#[cfg(onnx)]
pub mod second;

/// What the first listener is told before it starts.
#[derive(Debug, Clone)]
pub struct AsrOptions {
    /// "no", "nn" or "en".
    pub language: String,
    /// Whisper beam size — higher = more accurate, slower. Default 5.
    pub beam_size: i32,
    /// Names and terms it should be ready for.
    pub priming_terms: Vec<String>,
    /// Freeform context sentence prepended to the initial_prompt.
    pub context_description: Option<String>,
}

impl Default for AsrOptions {
    fn default() -> Self {
        Self {
            language: "no".into(),
            beam_size: 5,
            priming_terms: Vec::new(),
            context_description: None,
        }
    }
}

impl AsrOptions {
    /// Whisper's `initial_prompt`. It has room for 224 tokens, so it is kept short.
    pub fn initial_prompt(&self) -> Option<String> {
        let mut parts: Vec<String> = Vec::new();
        if let Some(ctx) = &self.context_description {
            let ctx = ctx.trim();
            if !ctx.is_empty() {
                parts.push(ctx.to_string());
            }
        }
        if !self.priming_terms.is_empty() {
            // Cap the term list so we stay well under Whisper's prompt window.
            let terms: Vec<&str> = self
                .priming_terms
                .iter()
                .map(|s| s.as_str())
                .take(48)
                .collect();
            parts.push(format!("Names and terms to expect: {}.", terms.join(", ")));
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_prompt_empty_when_no_context() {
        let o = AsrOptions::default();
        assert_eq!(o.initial_prompt(), None);
    }

    #[test]
    fn initial_prompt_with_context_only() {
        let o = AsrOptions {
            context_description: Some("A sermon about grace.".into()),
            ..Default::default()
        };
        assert_eq!(o.initial_prompt().as_deref(), Some("A sermon about grace."));
    }

    #[test]
    fn initial_prompt_with_terms_only() {
        let o = AsrOptions {
            priming_terms: vec!["kerygma".into(), "soteriologi".into()],
            ..Default::default()
        };
        assert_eq!(
            o.initial_prompt().as_deref(),
            Some("Names and terms to expect: kerygma, soteriologi."),
        );
    }

    #[test]
    fn initial_prompt_combines_context_and_terms() {
        let o = AsrOptions {
            context_description: Some("A theology lecture.".into()),
            priming_terms: vec!["kerygma".into()],
            ..Default::default()
        };
        assert_eq!(
            o.initial_prompt().as_deref(),
            Some("A theology lecture. Names and terms to expect: kerygma."),
        );
    }

    #[test]
    fn initial_prompt_caps_term_count() {
        let terms: Vec<String> = (0..100).map(|i| format!("term{i}")).collect();
        let o = AsrOptions {
            priming_terms: terms,
            ..Default::default()
        };
        let prompt = o.initial_prompt().unwrap();
        // 48-term cap → term0..term47 present, term48 absent
        assert!(prompt.contains("term47"));
        assert!(!prompt.contains("term48"));
    }
}
