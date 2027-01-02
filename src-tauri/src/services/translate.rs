//! Translating the captions, line by line, with the local language model.
//!
//! A model left to itself lets sentences slide from one line to the next, and then the text no
//! longer fits the picture. So each answer must repeat the line it translates — the schema
//! allows nothing else — before giving the translation.

use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Map, Value, json};

use crate::error::{AppError, AppResult};
use crate::model::{Caption, Project, TranslatedLine};
use crate::services::llm::Server;

/// Lines per request: enough to see the sentence, few enough to show progress.
const BATCH: usize = 12;
/// Lines before the batch, shown for context.
const BEFORE: usize = 3;

/// The languages the app translates between, by code.
pub fn language_name(code: &str) -> Option<&'static str> {
    Some(match code {
        "no" => "Norwegian Bokmål",
        "nn" => "Norwegian Nynorsk",
        "en" => "English",
        _ => return None,
    })
}

struct Request {
    system: String,
    user: String,
    schema: Value,
}

fn request(
    batch: &[&Caption],
    before: &[&Caption],
    from: &str,
    to: &str,
    names: &[String],
) -> Request {
    let mut system = format!(
        "You translate subtitles from {from} to {to}. Each numbered line is one subtitle; \
         sentences may run across lines. Write natural, spoken {to}, as short as the original. \
         Repeat each source line and give its translation; translate only the words in that \
         line, also when the sentence is unfinished. Keep names as they are. Add nothing."
    );
    if !names.is_empty() {
        system.push_str(&format!(" Names and terms: {}.", names.join(", ")));
    }
    let mut user = String::new();
    if !before.is_empty() {
        user.push_str("Said just before (do not translate):\n");
        for c in before {
            user.push_str(&format!("{}\n", c.text()));
        }
        user.push_str("\nTranslate:\n");
    }
    let mut properties = Map::new();
    let mut required = vec![];
    for (i, c) in batch.iter().enumerate() {
        let key = (i + 1).to_string();
        user.push_str(&format!("{key}: {}\n", c.text()));
        properties.insert(
            key.clone(),
            json!({
                "type": "object",
                "properties": {"source": {"const": c.text()}, to: {"type": "string"}},
                "required": ["source", to],
                "additionalProperties": false,
            }),
        );
        required.push(key);
    }
    Request {
        system,
        user,
        schema: json!({
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        }),
    }
}

fn read(answer: &Value, batch: &[&Caption], to: &str) -> Vec<TranslatedLine> {
    batch
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let text = answer[(i + 1).to_string()][to].as_str()?;
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            (!text.is_empty()).then(|| TranslatedLine {
                caption_id: c.id.clone(),
                source: c.text(),
                text,
            })
        })
        .collect()
}

/// Translate the captions in `ids` (all if `None`) to `to`. `on_lines` gets each finished batch.
pub async fn translate(
    server: &Server,
    project: &Project,
    to: &str,
    ids: Option<&[String]>,
    names: &[String],
    cancel: &AtomicBool,
    mut on_lines: impl FnMut(Vec<TranslatedLine>),
) -> AppResult<()> {
    let name = |code| {
        language_name(code).ok_or_else(|| AppError::Validation(format!("unknown language {code}")))
    };
    let (from, to) = (name(&project.language)?, name(to)?);
    let all: Vec<&Caption> = project.captions.iter().collect();
    let wanted = |c: &Caption| ids.is_none_or(|ids| ids.contains(&c.id));
    let mut at = 0;
    while at < all.len() {
        // A batch is a run of neighbours, so the model always sees connected speech.
        if !wanted(all[at]) {
            at += 1;
            continue;
        }
        let n = all[at..]
            .iter()
            .take(BATCH)
            .take_while(|c| wanted(c))
            .count();
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled);
        }
        let batch = &all[at..at + n];
        let r = request(batch, &all[at.saturating_sub(BEFORE)..at], from, to, names);
        let answer = server.ask(&r.system, &r.user, r.schema, cancel).await?;
        on_lines(read(&answer, batch, to));
        at += n;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Word;

    fn caption(id: &str, text: &str) -> Caption {
        Caption {
            id: id.into(),
            start_ms: 0,
            end_ms: 1,
            words: text.split(' ').map(|w| Word::new(w, 0, 1, 1.0)).collect(),
            speaker_id: None,
            style_id: None,
            notes: None,
            ai_generated: true,
            last_edited_at: 0,
        }
    }

    #[test]
    fn each_line_is_locked_to_its_source() {
        let (a, b, c) = (
            caption("a", "Hei."),
            caption("b", "Vi er"),
            caption("c", "her nå."),
        );
        let r = request(
            &[&b, &c],
            &[&a],
            "Norwegian Bokmål",
            "English",
            &["Grorud".into()],
        );
        assert_eq!(
            r.schema["properties"]["2"]["properties"]["source"]["const"],
            "her nå."
        );
        assert!(
            r.user
                .starts_with("Said just before (do not translate):\nHei.\n")
        );
        assert!(r.system.ends_with("Names and terms: Grorud."));
    }

    #[test]
    fn an_empty_translation_is_left_out() {
        let (a, b) = (caption("a", "Hei."), caption("b", "Ja."));
        let answer =
            json!({"1": {"source": "Hei.", "English": " Hi  there. "}, "2": {"English": ""}});
        let l = read(&answer, &[&a, &b], "English");
        assert_eq!(l.len(), 1);
        assert_eq!(
            (l[0].text.as_str(), l[0].source.as_str()),
            ("Hi there.", "Hei.")
        );
    }
}
