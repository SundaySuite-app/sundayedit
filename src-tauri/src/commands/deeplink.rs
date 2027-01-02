//! Sunday-link deep-link import commands — Phase 8.
//!
//! The native plugin (wired in `lib.rs`) emits the raw URL to the UI, which asks
//! `deeplink_parse_import` what it means and opens «Legg til opptak» filled in.

use crate::error::{AppError, AppResult};
use crate::services::deeplink::{ImportRequest, captions_callback_url, parse_import_url};

/// Parse a `sundayedit://import?…` URL into a validated [`ImportRequest`].
#[tauri::command]
pub fn deeplink_parse_import(url: String) -> AppResult<ImportRequest> {
    parse_import_url(&url)
}

/// Give the captions back to the Sunday app that sent the recording here. `recording_path` is
/// the file it sent, so it knows which one they belong to.
#[tauri::command]
pub fn send_back(return_to: String, sidecar_path: String, recording_path: String) -> AppResult<()> {
    // The scheme comes from a link anyone can make, so only our own apps are opened.
    if !return_to.starts_with("sunday") {
        return Err(AppError::Validation("not a Sunday app".into()));
    }
    let url = captions_callback_url(&return_to, &sidecar_path, Some(&recording_path))?;
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| AppError::Internal(e.to_string()))
}
