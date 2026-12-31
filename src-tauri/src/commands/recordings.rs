//! The list of recordings, and opening and saving their projects.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use super::{App, blocking, new_id, now_ms};
use crate::error::{AppError, AppResult};
use crate::model::{ExportConfig, Project, Style};
use crate::services::library::{Recording, RecordingSettings, RecordingState, Step};
use crate::services::video::{self, MediaKind};
use crate::services::wordlists::Term;
use crate::services::{pipeline, project_file, waveform};

/// A file the user wants to add, before anything is decided about it.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/NewFile.ts")]
pub struct NewFile {
    pub path: String,
    pub name: String,
    #[ts(type = "number")]
    pub duration_ms: i64,
    pub has_video: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/OpenedProject.ts")]
pub struct OpenedProject {
    pub project: Project,
    pub video_missing: bool,
    /// The same video, found next to where it used to be.
    pub found_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/ImportedProject.ts")]
pub struct ImportedProject {
    pub recording: Recording,
    /// Clips and timeline edits from the old app, which do not come along.
    pub had_editing: bool,
}

/// The user's choices for the app itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/Settings.ts")]
#[serde(default)]
pub struct Settings {
    /// Questions in the first round. 0 is all of them.
    pub first_round: u32,
    /// Play the clip when a question comes up.
    pub autoplay: bool,
    /// "no" or "en"
    pub ui_language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            first_round: 15,
            autoplay: true,
            ui_language: "no".into(),
        }
    }
}

#[tauri::command]
pub async fn recordings(app: State<'_, App>) -> AppResult<Vec<Recording>> {
    app.queue.library.recordings().await
}

#[tauri::command]
pub fn accepted_extensions() -> Vec<&'static str> {
    video::accepted_extensions()
}

/// Look at files the user dropped or chose.
#[tauri::command]
pub async fn inspect_files(paths: Vec<String>) -> AppResult<Vec<NewFile>> {
    blocking(move || {
        paths
            .into_iter()
            .map(|path| {
                let p = Path::new(&path);
                let meta = video::probe(p)?;
                if meta.audio_codec.is_none() {
                    return Err(AppError::NoSpeech);
                }
                Ok(NewFile {
                    name: p
                        .file_stem()
                        .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
                    duration_ms: meta.duration_ms,
                    has_video: meta.kind == MediaKind::Video,
                    path,
                })
            })
            .collect()
    })
    .await
}

/// Put files in the queue, all with the same settings.
#[tauri::command]
pub async fn add_recordings(
    app: State<'_, App>,
    files: Vec<NewFile>,
    settings: RecordingSettings,
) -> AppResult<Vec<Recording>> {
    let mut out = Vec::new();
    for f in files {
        let r = Recording {
            id: new_id(),
            name: f.name,
            source_path: f.path,
            has_video: f.has_video,
            duration_ms: f.duration_ms,
            settings: settings.clone(),
            state: RecordingState::Waiting,
            step: Step::Prepare,
            progress: 0.0,
            open_questions: 0,
            exported: vec![],
            error: None,
            created_at: now_ms(),
        };
        app.queue.library.put(&r).await?;
        out.push(r);
    }
    app.queue
        .library
        .set_setting("last_choice", &settings)
        .await?;
    app.queue.wake();
    Ok(out)
}

/// What the user chose last time, to start from.
#[tauri::command]
pub async fn last_choice(app: State<'_, App>) -> AppResult<Option<RecordingSettings>> {
    app.queue.library.setting("last_choice").await
}

#[tauri::command]
pub async fn pause_recording(app: State<'_, App>, id: String) -> AppResult<Recording> {
    app.queue.pause(&id).await
}

/// Go on listening. `language` starts over in another language; `same_language` means the user
/// has confirmed the one chosen.
#[tauri::command]
pub async fn resume_recording(
    app: State<'_, App>,
    id: String,
    language: Option<String>,
    same_language: bool,
) -> AppResult<Recording> {
    let library = &app.queue.library;
    let work = library.work_dir(&id);
    if let Some(language) = language {
        pipeline::forget(&work);
        library
            .update(&id, |r| {
                r.settings.language = language;
                r.step = Step::Prepare;
                r.progress = 0.0;
            })
            .await?;
    } else if same_language {
        std::fs::write(pipeline::language_confirmed_path(&work), "")?;
    }
    app.queue.resume(&id).await
}

/// Change the choices for a recording that has not been listened to yet.
#[tauri::command]
pub async fn change_recording(
    app: State<'_, App>,
    id: String,
    name: String,
    settings: RecordingSettings,
) -> AppResult<Recording> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::Validation("a recording needs a name".into()));
    }
    let library = &app.queue.library;
    // It may have started while the user was choosing.
    let _hold = app.queue.hold().await;
    if library.recording(&id).await?.state == RecordingState::Ready {
        return Err(AppError::Validation("it is already done".into()));
    }
    pipeline::forget(&library.work_dir(&id));
    library
        .update(&id, |r| {
            r.name = name;
            r.settings = settings;
            r.step = Step::Prepare;
            r.progress = 0.0;
        })
        .await
}

/// Point a recording that has not been listened to yet at a file that was moved.
#[tauri::command]
pub async fn relink_recording(
    app: State<'_, App>,
    id: String,
    path: String,
) -> AppResult<Recording> {
    app.queue
        .library
        .update(&id, |r| r.source_path = path)
        .await?;
    app.queue.resume(&id).await
}

/// Take a recording off the list. The video itself is never touched.
#[tauri::command]
pub async fn remove_recording(app: State<'_, App>, id: String) -> AppResult<()> {
    app.queue.remove(&id).await
}

#[tauri::command]
pub async fn open_project(app: State<'_, App>, id: String) -> AppResult<OpenedProject> {
    let project = app.queue.library.project(&id).await?;
    blocking(move || {
        let video = Path::new(&project.video_path);
        let video_missing = !video.exists();
        let mut found_at = None;
        if video_missing && let Some(dir) = video.parent() {
            let name = video.file_name().and_then(|n| n.to_str());
            found_at =
                video::find_relink_candidate(&project.video_content_hash, &[dir.into()], name)?
                    .map(|p| p.to_string_lossy().into_owned());
        }
        Ok(OpenedProject {
            project,
            video_missing,
            found_at,
        })
    })
    .await
}

#[tauri::command]
pub async fn save_project(app: State<'_, App>, project: Project) -> AppResult<Recording> {
    app.queue.library.save_project(&project).await
}

/// Use the file at `path` as the project's video from now on.
#[tauri::command]
pub async fn relink_project(project: Project, path: String) -> AppResult<Project> {
    blocking(move || {
        let p = Path::new(&path);
        let meta = video::probe(p)?;
        if (meta.duration_ms - project.video_duration_ms).abs() > 1000 {
            return Err(AppError::Validation(
                "that file does not have the same length as the recording".into(),
            ));
        }
        let mut next = project;
        next.video_content_hash = video::content_hash(p)?;
        next.video_width = meta.width;
        next.video_height = meta.height;
        next.video_fps = meta.fps;
        next.video_path = path;
        next.updated_at = now_ms();
        Ok(next)
    })
    .await
}

/// Bring in a `.sundayedit` file as a new recording. The file itself is only read.
#[tauri::command]
pub async fn import_project(app: State<'_, App>, path: String) -> AppResult<ImportedProject> {
    import(&app, PathBuf::from(path)).await
}

async fn import(app: &App, path: PathBuf) -> AppResult<ImportedProject> {
    let library = &app.queue.library;
    let loaded = project_file::load(&path).await?;
    let mut p = loaded.project;
    p.id = new_id();
    if p.word_list_id.is_some() || !loaded.glossary.is_empty() {
        p.word_list_id = None;
    }
    if !loaded.glossary.is_empty() {
        let list = new_id();
        library.put_word_list(&list, &p.name).await?;
        for t in loaded.glossary {
            let term = Term {
                id: new_id(),
                term: t.term,
                aliases: t.aliases,
                // The old app corrected these without asking too.
                confirmed: true,
                used: 1,
            };
            library.put_term(&list, &term).await?;
        }
        p.word_list_id = Some(list);
    }
    let recording = Recording {
        id: p.id.clone(),
        name: p.name.clone(),
        source_path: p.video_path.clone(),
        has_video: p.video_width > 0,
        duration_ms: p.video_duration_ms,
        settings: RecordingSettings {
            language: match p.language.as_str() {
                "en" | "nn" => p.language.clone(),
                _ => "no".into(),
            },
            word_list_id: p.word_list_id.clone(),
            topic: p.context_description.clone().unwrap_or_default(),
            split_speakers: false,
            return_to: None,
        },
        state: RecordingState::Ready,
        step: Step::Questions,
        progress: 1.0,
        open_questions: 0,
        exported: vec![],
        error: None,
        created_at: now_ms(),
    };
    library.put(&recording).await?;
    let recording = library.save_project(&p).await?;
    Ok(ImportedProject {
        recording,
        had_editing: loaded.had_editing,
    })
}

/// Where in the recording there are unanswered questions, in milliseconds.
#[tauri::command]
pub async fn doubt_marks(app: State<'_, App>, id: String) -> AppResult<Vec<f64>> {
    let p = app.queue.library.project(&id).await?;
    Ok(p.open_places().into_iter().map(|ms| ms as f64).collect())
}

/// Sound the UI can always play, for videos it cannot. Made if it is not there.
#[tauri::command]
pub async fn sound_file(app: State<'_, App>, id: String) -> AppResult<String> {
    let audio = pipeline::audio_path(&app.queue.library.work_dir(&id));
    let source = app.queue.library.recording(&id).await?.source_path;
    blocking(move || {
        if !audio.exists() {
            waveform::extract_audio(Path::new(&source), &audio)?;
        }
        Ok(audio.to_string_lossy().into_owned())
    })
    .await
}

/// Loudness, 20 values a second. Made from the video if it is not there yet.
#[tauri::command]
pub async fn loudness(app: State<'_, App>, id: String) -> AppResult<tauri::ipc::Response> {
    let library = &app.queue.library;
    let work = library.work_dir(&id);
    let source = library.recording(&id).await?.source_path;
    let bytes = blocking(move || {
        let file = pipeline::loudness_path(&work);
        if !file.exists() {
            let audio = pipeline::audio_path(&work);
            if !audio.exists() {
                waveform::extract_audio(Path::new(&source), &audio)?;
            }
            let l = waveform::loudness(&waveform::read_samples(&audio)?);
            std::fs::write(&file, l)?;
        }
        Ok(std::fs::read(file)?)
    })
    .await?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
pub async fn settings(app: State<'_, App>) -> AppResult<Settings> {
    Ok(app
        .queue
        .library
        .setting("settings")
        .await?
        .unwrap_or_default())
}

#[tauri::command]
pub async fn save_settings(app: State<'_, App>, settings: Settings) -> AppResult<()> {
    app.queue.library.set_setting("settings", &settings).await
}

/// The four looks to choose from.
#[tauri::command]
pub fn looks() -> Vec<Style> {
    Style::looks()
}

/// Use this look for every new recording.
#[tauri::command]
pub async fn save_default_style(
    app: State<'_, App>,
    style: Style,
    config: ExportConfig,
) -> AppResult<()> {
    app.queue
        .library
        .set_setting("style", &(style, config))
        .await
}
