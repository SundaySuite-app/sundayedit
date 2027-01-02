//! Who says what: matching voices to captions, and naming, merging and colouring speakers.
//! `services::voices` finds the voices. Everything here is pure.

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::model::{Project, Speaker};

/// One diarization turn from the engine. `speaker` is an opaque label like
/// "SPEAKER_00"; we map it to a friendly roster entry in `assign_speakers`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeakerTurn {
    pub start_ms: i64,
    pub end_ms: i64,
    pub speaker: String,
}

/// Distinct, accessible colours assigned to detected speakers in order.
const SPEAKER_COLORS: &[&str] = &[
    "#CDB4FF", "#7FDDE8", "#FF9FCB", "#FFC48A", "#B7E08A", "#9FC3FF", "#E8D38A", "#D8B8A6",
];

/// Temporal overlap of two `[start, end]` ranges in ms (0 if disjoint).
fn overlap_ms(a_start: i64, a_end: i64, b_start: i64, b_end: i64) -> i64 {
    (a_end.min(b_end) - a_start.max(b_start)).max(0)
}

/// Assign a speaker to every caption by picking the turn label with the
/// most overlap, and build the project's speaker roster (auto names "Taler
/// 1…N" + distinct colours), ordered by first appearance in time. Captions
/// with no overlapping turn are left unassigned. Pure.
pub fn assign_speakers(project: &Project, turns: &[SpeakerTurn], now_ms: i64) -> Project {
    use std::collections::HashMap;

    // Roster: labels in order of first appearance (turns sorted by start).
    let mut sorted = turns.to_vec();
    sorted.sort_by_key(|t| (t.start_ms, t.end_ms));
    let mut label_to_id: HashMap<String, String> = HashMap::new();
    let mut speakers: Vec<Speaker> = Vec::new();
    for t in &sorted {
        if !label_to_id.contains_key(&t.speaker) {
            let idx = speakers.len();
            let id = format!("spk:{idx}");
            label_to_id.insert(t.speaker.clone(), id.clone());
            speakers.push(Speaker {
                id,
                display_name: format!("Taler {}", idx + 1),
                color_hex: Some(SPEAKER_COLORS[idx % SPEAKER_COLORS.len()].to_string()),
            });
        }
    }

    let mut next = project.clone();
    for cap in next.captions.iter_mut() {
        // Best overlap across all turns.
        let mut best_label: Option<&str> = None;
        let mut best_overlap = 0i64;
        for t in turns {
            let ov = overlap_ms(cap.start_ms, cap.end_ms, t.start_ms, t.end_ms);
            if ov > best_overlap {
                best_overlap = ov;
                best_label = Some(&t.speaker);
            }
        }
        let new_id = best_label.and_then(|l| label_to_id.get(l)).cloned();
        if new_id != cap.speaker_id {
            cap.speaker_id = new_id;
            cap.last_edited_at = now_ms;
        }
    }

    next.speakers = speakers;
    next.updated_at = now_ms;
    next
}

/// The id of the speaker called `name`, added to the roster if nobody has that name yet.
pub fn speaker_named(project: &mut Project, name: &str) -> String {
    if let Some(s) = project
        .speakers
        .iter()
        .find(|s| s.display_name.eq_ignore_ascii_case(name))
    {
        return s.id.clone();
    }
    let used: Vec<&str> = project
        .speakers
        .iter()
        .filter_map(|s| s.color_hex.as_deref())
        .collect();
    let color = SPEAKER_COLORS
        .iter()
        .find(|c| !used.contains(*c))
        .unwrap_or(&SPEAKER_COLORS[project.speakers.len() % SPEAKER_COLORS.len()]);
    let id = uuid::Uuid::now_v7().to_string();
    project.speakers.push(Speaker {
        id: id.clone(),
        display_name: name.to_string(),
        color_hex: Some(color.to_string()),
    });
    id
}

/// Merge `remove_id` into `keep_id`: re-attribute that speaker's captions,
/// then drop it from the roster. For when diarization split one person.
pub fn merge_speakers(
    project: &Project,
    keep_id: &str,
    remove_id: &str,
    now_ms: i64,
) -> AppResult<Project> {
    if keep_id == remove_id {
        return Err(AppError::Validation(
            "cannot merge a speaker into itself".into(),
        ));
    }
    if !project.speakers.iter().any(|s| s.id == keep_id) {
        return Err(AppError::NotFound {
            entity: "speaker",
            id: keep_id.to_string(),
        });
    }
    if !project.speakers.iter().any(|s| s.id == remove_id) {
        return Err(AppError::NotFound {
            entity: "speaker",
            id: remove_id.to_string(),
        });
    }

    let mut next = project.clone();
    for cap in next.captions.iter_mut() {
        if cap.speaker_id.as_deref() == Some(remove_id) {
            cap.speaker_id = Some(keep_id.to_string());
            cap.last_edited_at = now_ms;
        }
    }
    next.speakers.retain(|s| s.id != remove_id);
    next.updated_at = now_ms;
    Ok(next)
}

pub fn rename_speaker(
    project: &Project,
    speaker_id: &str,
    name: &str,
    now_ms: i64,
) -> AppResult<Project> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::Validation("speaker name cannot be empty".into()));
    }
    let mut next = project.clone();
    let s = next
        .speakers
        .iter_mut()
        .find(|s| s.id == speaker_id)
        .ok_or_else(|| AppError::NotFound {
            entity: "speaker",
            id: speaker_id.to_string(),
        })?;
    s.display_name = name.to_string();
    next.updated_at = now_ms;
    Ok(next)
}

pub fn set_speaker_color(
    project: &Project,
    speaker_id: &str,
    color_hex: &str,
    now_ms: i64,
) -> AppResult<Project> {
    let mut next = project.clone();
    let s = next
        .speakers
        .iter_mut()
        .find(|s| s.id == speaker_id)
        .ok_or_else(|| AppError::NotFound {
            entity: "speaker",
            id: speaker_id.to_string(),
        })?;
    s.color_hex = Some(color_hex.to_string());
    next.updated_at = now_ms;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Caption, Style, Word};

    fn caption(id: &str, start: i64, end: i64) -> Caption {
        Caption {
            id: id.into(),
            start_ms: start,
            end_ms: end,
            words: vec![Word::new("x", start, end, 90.0)],
            speaker_id: None,
            style_id: None,
            notes: None,
            ai_generated: true,
            last_edited_at: 0,
        }
    }

    fn project_with(captions: Vec<Caption>, speakers: Vec<Speaker>) -> Project {
        Project {
            id: "p".into(),
            name: "t".into(),
            video_path: "/x".into(),
            video_content_hash: "h".into(),
            video_duration_ms: 60_000,
            video_width: 0,
            video_height: 0,
            video_fps: 0.0,
            audio_wav_path: None,
            language: "no".into(),
            default_style: Style::default(),
            context_description: None,
            captions,
            speakers,
            export_config: crate::model::ExportConfig::default(),
            created_at: 0,
            updated_at: 0,
            questions: vec![],
            translations: vec![],
            word_list_id: None,
        }
    }

    fn turn(start_ms: i64, end_ms: i64, speaker: &str) -> SpeakerTurn {
        SpeakerTurn {
            start_ms,
            end_ms,
            speaker: speaker.into(),
        }
    }

    // ── parse ────────────────────────────────────────────────────────────────
    // ── assign ───────────────────────────────────────────────────────────────
    #[test]
    fn assigns_by_max_overlap_and_builds_roster() {
        let p = project_with(
            vec![
                caption("c1", 0, 1000),
                caption("c2", 1000, 2000),
                caption("c3", 2000, 3000),
            ],
            vec![],
        );
        let turns = vec![turn(0, 1100, "SPEAKER_00"), turn(1100, 3000, "SPEAKER_01")];
        let out = assign_speakers(&p, &turns, 99);

        // roster: two speakers, ordered by first appearance, distinct colours
        assert_eq!(out.speakers.len(), 2);
        assert_eq!(out.speakers[0].display_name, "Taler 1");
        assert_eq!(out.speakers[1].display_name, "Taler 2");
        assert_ne!(out.speakers[0].color_hex, out.speakers[1].color_hex);

        // c1 fully in turn0 → spk:0; c2 mostly turn1 (900 vs 100) → spk:1; c3 → spk:1
        assert_eq!(out.captions[0].speaker_id.as_deref(), Some("spk:0"));
        assert_eq!(out.captions[1].speaker_id.as_deref(), Some("spk:1"));
        assert_eq!(out.captions[2].speaker_id.as_deref(), Some("spk:1"));
    }

    #[test]
    fn caption_with_no_overlap_is_unassigned() {
        let p = project_with(vec![caption("c1", 5000, 6000)], vec![]);
        let turns = vec![turn(0, 1000, "SPEAKER_00")];
        let out = assign_speakers(&p, &turns, 1);
        assert_eq!(out.captions[0].speaker_id, None);
    }

    #[test]
    fn roster_order_follows_time_not_label() {
        // SPEAKER_01 speaks first in time → becomes Taler 1.
        let p = project_with(vec![caption("c1", 0, 1000)], vec![]);
        let turns = vec![turn(2000, 3000, "SPEAKER_00"), turn(0, 1000, "SPEAKER_01")];
        let out = assign_speakers(&p, &turns, 1);
        assert_eq!(out.speakers[0].id, "spk:0");
        // first-by-time is SPEAKER_01, mapped to spk:0
        assert_eq!(out.captions[0].speaker_id.as_deref(), Some("spk:0"));
    }

    // ── merge / rename / colour ────────────────────────────────────────────────
    #[test]
    fn merge_reattributes_and_drops_speaker() {
        let mut p = project_with(
            vec![caption("c1", 0, 1000), caption("c2", 1000, 2000)],
            vec![
                Speaker {
                    id: "spk:0".into(),
                    display_name: "Taler 1".into(),
                    color_hex: None,
                },
                Speaker {
                    id: "spk:1".into(),
                    display_name: "Taler 2".into(),
                    color_hex: None,
                },
            ],
        );
        p.captions[0].speaker_id = Some("spk:0".into());
        p.captions[1].speaker_id = Some("spk:1".into());

        let out = merge_speakers(&p, "spk:0", "spk:1", 5).unwrap();
        assert_eq!(out.speakers.len(), 1);
        assert_eq!(
            out.captions[1].speaker_id.as_deref(),
            Some("spk:0"),
            "c2 reattributed"
        );
    }

    #[test]
    fn merge_validates_ids() {
        let p = project_with(
            vec![],
            vec![Speaker {
                id: "spk:0".into(),
                display_name: "T".into(),
                color_hex: None,
            }],
        );
        assert!(
            merge_speakers(&p, "spk:0", "spk:0", 1).is_err(),
            "self-merge"
        );
        assert!(
            merge_speakers(&p, "spk:0", "ghost", 1).is_err(),
            "missing remove"
        );
        assert!(
            merge_speakers(&p, "ghost", "spk:0", 1).is_err(),
            "missing keep"
        );
    }

    #[test]
    fn rename_and_color_update_roster() {
        let p = project_with(
            vec![],
            vec![Speaker {
                id: "spk:0".into(),
                display_name: "Taler 1".into(),
                color_hex: None,
            }],
        );
        let renamed = rename_speaker(&p, "spk:0", "Pastor Lars", 5).unwrap();
        assert_eq!(renamed.speakers[0].display_name, "Pastor Lars");
        assert!(rename_speaker(&p, "spk:0", "  ", 5).is_err());

        let colored = set_speaker_color(&p, "spk:0", "#FF0000", 5).unwrap();
        assert_eq!(colored.speakers[0].color_hex.as_deref(), Some("#FF0000"));
        assert!(set_speaker_color(&p, "ghost", "#FF0000", 5).is_err());
    }

    #[test]
    fn overlap_is_zero_when_disjoint() {
        assert_eq!(overlap_ms(0, 100, 200, 300), 0);
        assert_eq!(overlap_ms(0, 200, 100, 300), 100);
    }
}
