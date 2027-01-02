//! SundayEdit — local captioning that asks when it is unsure.
//!
//! Entry point. Wires up logging, registers all Tauri command handlers,
//! and runs the Tauri runtime. The actual work happens in `services::*`.

pub mod account;
pub mod commands;
pub mod error;
pub mod model;
pub mod services;

use tauri::{Emitter, Manager, RunEvent};

use commands::App;
use services::library::Library;
use services::queue::Queue;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,ort=warn".into()),
        )
        .with_target(false)
        .init();

    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init());

    // Auto-update + relaunch + deep-link import are desktop-only.
    #[cfg(desktop)]
    {
        builder = builder
            .plugin(tauri_plugin_updater::Builder::new().build())
            .plugin(tauri_plugin_process::init())
            .plugin(tauri_plugin_deep_link::init());
    }

    builder
        // Sunday-link (Phase 8): forward inbound `sundayedit://import?…` URLs
        // to the renderer, which validates them via `deeplink_parse_import`
        // and drives the import. The URL scheme itself is registered by the
        // bundler from `tauri.conf.json` → plugins.deep-link.
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            let library = tauri::async_runtime::block_on(Library::open(&data))?;
            let models = library.models_dir();
            let handle = app.handle().clone();
            let queue = Queue::new(
                library,
                models.clone(),
                Box::new(move |event| {
                    let _ = handle.emit("queue", event);
                }),
            );
            tauri::async_runtime::spawn(queue.clone().work());
            app.manage(App {
                queue,
                models,
                resources: app.path().resource_dir().ok(),
                download: Default::default(),
                export: Default::default(),
                translation: Default::default(),
                llama: Default::default(),
            });
            #[cfg(desktop)]
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                let handle = app.handle().clone();
                app.deep_link().on_open_url(move |event| {
                    for url in event.urls() {
                        let _ = handle.emit("deep-link://import", url.to_string());
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::account::sunday_account_status,
            commands::account::sunday_sign_out,
            commands::deeplink::deeplink_parse_import,
            commands::deeplink::send_back,
            commands::edit::answer_question,
            commands::edit::skip_question,
            commands::edit::set_caption_text,
            commands::edit::split_caption,
            commands::edit::merge_captions,
            commands::edit::delete_caption,
            commands::edit::resize_caption,
            commands::edit::set_speaker,
            commands::edit::rename_speaker,
            commands::edit::set_speaker_color,
            commands::edit::find_text,
            commands::edit::replace_text,
            commands::export::files_in_the_way,
            commands::export::export_files,
            commands::export::cancel_export,
            commands::export::preview_frame,
            commands::models::model_packs,
            commands::models::free_space,
            commands::models::download_pack,
            commands::models::cancel_download,
            commands::models::delete_pack,
            commands::recordings::recordings,
            commands::recordings::accepted_extensions,
            commands::recordings::inspect_files,
            commands::recordings::add_recordings,
            commands::recordings::last_choice,
            commands::recordings::pause_recording,
            commands::recordings::resume_recording,
            commands::recordings::change_recording,
            commands::recordings::relink_recording,
            commands::recordings::remove_recording,
            commands::recordings::open_project,
            commands::recordings::save_project,
            commands::recordings::relink_project,
            commands::recordings::import_project,
            commands::recordings::loudness,
            commands::recordings::doubt_marks,
            commands::recordings::sound_file,
            commands::recordings::settings,
            commands::recordings::save_settings,
            commands::recordings::looks,
            commands::recordings::save_default_style,
            commands::translate::translate_project,
            commands::translate::cancel_translation,
            commands::wordlists::word_lists,
            commands::wordlists::save_word_list,
            commands::wordlists::delete_word_list,
            commands::wordlists::save_term,
            commands::wordlists::delete_term,
            commands::wordlists::remember_answer,
        ])
        .build(tauri::generate_context!())
        .expect("error while starting the app")
        .run(|handle, event| {
            if let RunEvent::Exit = event {
                stop_everything(handle.state::<App>().inner());
            }
        });
}

/// Give ffmpeg and the language model a moment to stop, so neither outlives the app.
fn stop_everything(app: &App) {
    let jobs = [&app.export, &app.translation, &app.download];
    jobs.iter().for_each(|j| j.stop());
    // Not left to the translation to notice: the process is gone before the app is.
    app.llama.kill();
    for _ in 0..40 {
        if !jobs.iter().any(|j| j.is_busy()) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}
