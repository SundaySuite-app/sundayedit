//! Translation.

use serde::Serialize;
use tauri::{Emitter, State, Window};
use ts_rs::TS;

use super::App;
use crate::error::{AppError, AppResult};
use crate::model::{Project, TranslatedLine};
use crate::services::asr::packs::{self, ModelPack};
use crate::services::llm::{Server, server_path};
use crate::services::{translate, wordlists};

/// Sent as the lines get done, so the user can read along.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/TranslatedBatch.ts")]
pub struct TranslatedBatch {
    pub project_id: String,
    pub language: String,
    pub lines: Vec<TranslatedLine>,
}

/// Translate all lines, or the ones in `caption_ids`. The lines arrive as «translated» events.
#[tauri::command]
pub async fn translate_project(
    window: Window,
    app: State<'_, App>,
    project: Project,
    language: String,
    caption_ids: Option<Vec<String>>,
) -> AppResult<()> {
    if !ModelPack::Translation.is_installed(&app.models) {
        return Err(AppError::ModelsMissing);
    }
    let program = server_path(app.resources.as_deref())
        .ok_or_else(|| AppError::Internal("the translation program is missing".into()))?;
    let (_one, cancel) = app.translation.start().await;
    // One big model in memory at a time.
    let _hold = app.queue.hold().await;
    let mut names = match &project.word_list_id {
        Some(l) => app.queue.library.terms(l).await?,
        None => vec![],
    }
    .into_iter()
    .map(|t| t.term)
    .take(40)
    .collect::<Vec<_>>();
    names.extend(wordlists::names_in(
        project.context_description.as_deref().unwrap_or_default(),
    ));
    let server = Server::start(
        &program,
        &packs::translation_model(&app.models),
        &app.llama,
        &cancel,
    )
    .await?;
    translate::translate(
        &server,
        &project,
        &language,
        caption_ids.as_deref(),
        &names,
        &cancel,
        |lines| {
            let batch = TranslatedBatch {
                project_id: project.id.clone(),
                language: language.clone(),
                lines,
            };
            let _ = window.emit("translated", batch);
        },
    )
    .await
}

#[tauri::command]
pub fn cancel_translation(app: State<'_, App>) {
    app.translation.stop();
}
