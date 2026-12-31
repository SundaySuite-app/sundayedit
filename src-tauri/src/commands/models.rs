//! Downloading and deleting models.

use tauri::{Emitter, State, Window};

use super::App;
use crate::error::{AppError, AppResult};
use crate::services::asr::packs::{self, ModelPack, ModelPackInfo};
use crate::services::llm::server_path;

#[tauri::command]
pub fn model_packs(app: State<'_, App>) -> Vec<ModelPackInfo> {
    let can_translate = server_path(app.resources.as_deref()).is_some();
    ModelPack::ALL
        .into_iter()
        .filter(|p| can_translate || *p != ModelPack::Translation)
        .map(|p| p.info(&app.models))
        .collect()
}

/// Free space where the models are kept, in bytes.
#[tauri::command]
pub fn free_space(app: State<'_, App>) -> AppResult<u64> {
    std::fs::create_dir_all(&app.models)?;
    Ok(fs4::available_space(&app.models)?)
}

#[tauri::command]
pub async fn download_pack(window: Window, app: State<'_, App>, pack: ModelPack) -> AppResult<()> {
    let (_one, cancel) = app.download.start().await;
    let mut last = std::time::Instant::now();
    packs::download(pack, &app.models, &cancel, |p| {
        if p.done_bytes == p.total_bytes || last.elapsed().as_millis() > 200 {
            last = std::time::Instant::now();
            let _ = window.emit("pack", p);
        }
    })
    .await
}

#[tauri::command]
pub fn cancel_download(app: State<'_, App>) {
    app.download.stop();
}

#[tauri::command]
pub async fn delete_pack(app: State<'_, App>, pack: ModelPack) -> AppResult<()> {
    if app.download.is_busy() || app.translation.is_busy() {
        return Err(AppError::Validation("the models are in use".into()));
    }
    // Nobody may be reading them.
    let _hold = app.queue.hold().await;
    packs::delete(pack, &app.models)
}
