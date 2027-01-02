//! Changes to the text. Each takes the project and returns the next one, so the UI can undo by
//! keeping the previous.

use super::now_ms;
use crate::error::AppResult;
use crate::model::Project;
use crate::services::find_replace::{self, FindMatch, FindOptions};
use crate::services::{diarize, operations as op, questions};

#[tauri::command]
pub fn answer_question(project: Project, id: String, answer: String) -> AppResult<Project> {
    questions::answer(&project, &id, &answer, now_ms())
}

#[tauri::command]
pub fn skip_question(project: Project, id: String) -> AppResult<Project> {
    questions::skip(&project, &id, now_ms())
}

#[tauri::command]
pub fn set_caption_text(project: Project, caption_id: String, text: String) -> AppResult<Project> {
    op::set_caption_text(&project, &caption_id, &text, now_ms())
}

#[tauri::command]
pub fn split_caption(
    project: Project,
    caption_id: String,
    word_index: usize,
) -> AppResult<Project> {
    op::split_caption(&project, &caption_id, word_index, now_ms(), super::new_id())
}

#[tauri::command]
pub fn merge_captions(project: Project, caption_ids: Vec<String>) -> AppResult<Project> {
    let ids: Vec<&str> = caption_ids.iter().map(String::as_str).collect();
    op::merge_captions(&project, &ids, now_ms())
}

#[tauri::command]
pub fn delete_caption(project: Project, caption_id: String) -> AppResult<Project> {
    op::delete_caption(&project, &caption_id, now_ms())
}

#[tauri::command]
pub fn resize_caption(
    project: Project,
    caption_id: String,
    start_ms: i64,
    end_ms: i64,
) -> AppResult<Project> {
    op::resize_caption(&project, &caption_id, start_ms, end_ms, now_ms())
}

/// An empty name means nobody in particular.
#[tauri::command]
pub fn set_speaker(project: Project, caption_id: String, name: String) -> AppResult<Project> {
    op::set_speaker(&project, &caption_id, &name, now_ms())
}

#[tauri::command]
pub fn rename_speaker(project: Project, speaker_id: String, name: String) -> AppResult<Project> {
    questions::name_speaker(&project, &speaker_id, name.trim(), now_ms())
}

#[tauri::command]
pub fn set_speaker_color(
    project: Project,
    speaker_id: String,
    color: String,
) -> AppResult<Project> {
    diarize::set_speaker_color(&project, &speaker_id, &color, now_ms())
}

#[tauri::command]
pub fn find_text(project: Project, options: FindOptions) -> AppResult<Vec<FindMatch>> {
    find_replace::find_all(&project, &options)
}

#[tauri::command]
pub fn replace_text(
    project: Project,
    options: FindOptions,
    replacement: String,
) -> AppResult<Project> {
    find_replace::replace_all(&project, &options, &replacement, now_ms()).map(|(p, _)| p)
}
