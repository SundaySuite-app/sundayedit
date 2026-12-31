//! Word lists.

use tauri::State;

use super::{App, new_id};
use crate::error::AppResult;
use crate::services::wordlists::{Term, WordList, remember};

#[tauri::command]
pub async fn word_lists(app: State<'_, App>) -> AppResult<Vec<WordList>> {
    app.queue.library.word_lists().await
}

/// Make a list, or rename the one with this id. Returns its id.
#[tauri::command]
pub async fn save_word_list(
    app: State<'_, App>,
    id: Option<String>,
    name: String,
) -> AppResult<String> {
    let id = id.unwrap_or_else(new_id);
    app.queue.library.put_word_list(&id, &name).await?;
    Ok(id)
}

#[tauri::command]
pub async fn delete_word_list(app: State<'_, App>, id: String) -> AppResult<()> {
    app.queue.library.remove_word_list(&id).await
}

/// Add or change a word. A new one has an empty id.
#[tauri::command]
pub async fn save_term(app: State<'_, App>, list_id: String, term: Term) -> AppResult<Term> {
    let mut term = term;
    if term.id.is_empty() {
        term.id = new_id();
    }
    app.queue.library.put_term(&list_id, &term).await?;
    Ok(term)
}

#[tauri::command]
pub async fn delete_term(app: State<'_, App>, id: String) -> AppResult<()> {
    app.queue.library.remove_term(&id).await
}

/// Suggest an answer for the list. It does nothing on its own until the user confirms it.
#[tauri::command]
pub async fn remember_answer(
    app: State<'_, App>,
    list_id: String,
    answer: String,
    heard: String,
) -> AppResult<Option<Term>> {
    let library = &app.queue.library;
    let mut terms = library.terms(&list_id).await?;
    let changed = remember(&mut terms, &answer, &heard, new_id());
    if let Some(t) = &changed {
        library.put_term(&list_id, t).await?;
    }
    Ok(changed)
}
