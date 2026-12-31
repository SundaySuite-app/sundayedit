//! Finished files.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{Emitter, State, Window};
use ts_rs::TS;

use super::{App, blocking};
use crate::error::{AppError, AppResult};
use crate::model::Project;
use crate::services::{burnin, export};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "../../src/lib/bindings/ExportFormat.ts")]
pub enum ExportFormat {
    Srt,
    Vtt,
    Ass,
    Docx,
    Txt,
    Mp4,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/ExportRequest.ts")]
pub struct ExportRequest {
    pub folder: String,
    pub name: String,
    pub formats: Vec<ExportFormat>,
    /// The project's own language and/or translations of it.
    pub languages: Vec<String>,
    /// A smaller video, for sharing.
    pub small_video: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/ExportedFile.ts")]
pub struct ExportedFile {
    pub format: ExportFormat,
    pub language: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/ExportProgress.ts")]
pub struct ExportProgress {
    pub format: ExportFormat,
    pub language: String,
    /// 0..1; 1 means the file is saved.
    pub fraction: f32,
}

impl ExportFormat {
    fn extension(self) -> &'static str {
        match self {
            Self::Srt => "srt",
            Self::Vtt => "vtt",
            Self::Ass => "ass",
            Self::Docx => "docx",
            Self::Txt => "txt",
            Self::Mp4 => "mp4",
        }
    }
}

/// Every file the request makes, text first because it is done at once.
fn plan(project: &Project, r: &ExportRequest) -> AppResult<Vec<ExportedFile>> {
    let name = r.name.trim();
    if name.is_empty() || name.contains(['/', '\\', ':']) || name.starts_with('.') {
        return Err(AppError::Validation("that file name cannot be used".into()));
    }
    let mut out = Vec::new();
    let (video, text): (Vec<ExportFormat>, Vec<ExportFormat>) =
        r.formats.iter().partition(|f| **f == ExportFormat::Mp4);
    for f in text.into_iter().chain(video) {
        for l in &r.languages {
            let mark = if *l == project.language && r.languages.len() == 1 {
                String::new()
            } else {
                format!(".{l}")
            };
            let mut path = Path::new(&r.folder).join(format!("{name}{mark}.{}", f.extension()));
            // Never write over the recording itself, also when only the case differs.
            if path.to_string_lossy().to_lowercase() == project.video_path.to_lowercase() {
                path = Path::new(&r.folder).join(format!("{name}{mark} (2).{}", f.extension()));
            }
            out.push(ExportedFile {
                format: f,
                language: l.clone(),
                path: path.to_string_lossy().into_owned(),
            });
        }
    }
    Ok(out)
}

/// Files that are already there and would be replaced.
#[tauri::command]
pub fn files_in_the_way(project: Project, request: ExportRequest) -> AppResult<Vec<String>> {
    Ok(plan(&project, &request)?
        .into_iter()
        .map(|f| f.path)
        .filter(|p| Path::new(p).exists())
        .collect())
}

#[tauri::command]
pub async fn export_files(
    window: Window,
    app: State<'_, App>,
    project: Project,
    request: ExportRequest,
) -> AppResult<Vec<ExportedFile>> {
    let (_one, cancel) = app.export.start().await;
    let id = project.id.clone();
    let files = blocking(move || {
        let files = plan(&project, &request)?;
        for f in &files {
            let tell = |fraction| {
                let _ = window.emit(
                    "export",
                    ExportProgress {
                        format: f.format,
                        language: f.language.clone(),
                        fraction,
                    },
                );
            };
            tell(0.0);
            let p = if f.language == project.language {
                project.clone()
            } else {
                export::translated(&project, &f.language)?
            };
            let path = PathBuf::from(&f.path);
            match f.format {
                ExportFormat::Srt => std::fs::write(&path, export::write_srt(&p))?,
                ExportFormat::Vtt => std::fs::write(&path, export::write_vtt(&p))?,
                ExportFormat::Ass => std::fs::write(&path, export::write_ass(&p))?,
                ExportFormat::Txt => std::fs::write(&path, export::write_txt(&p))?,
                ExportFormat::Docx => std::fs::write(&path, export::write_docx(&p)?)?,
                ExportFormat::Mp4 => {
                    burnin::render(&p, &path, request.small_video, &tell, &cancel)?;
                }
            }
            tell(1.0);
        }
        Ok(files)
    })
    .await?;
    app.queue
        .library
        .update(&id, |r| {
            for f in &files {
                let e = f.format.extension().to_string();
                if !r.exported.contains(&e) {
                    r.exported.push(e);
                }
            }
        })
        .await?;
    Ok(files)
}

#[tauri::command]
pub fn cancel_export(app: State<'_, App>) {
    app.export.stop();
}

/// One frame exactly as it will look in the finished video (JPEG).
#[tauri::command]
pub async fn preview_frame(project: Project, at_ms: i64) -> AppResult<tauri::ipc::Response> {
    let jpeg = blocking(move || burnin::still(&project, at_ms)).await?;
    Ok(tauri::ipc::Response::new(jpeg))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(name: &str, languages: &[&str]) -> ExportRequest {
        ExportRequest {
            folder: "/v".into(),
            name: name.into(),
            formats: vec![ExportFormat::Mp4, ExportFormat::Srt],
            languages: languages.iter().map(|s| s.to_string()).collect(),
            small_video: false,
        }
    }

    #[test]
    fn the_recording_is_never_overwritten() {
        let mut p = Project::sample();
        p.video_path = "/v/Preken.MP4".into();
        let f = plan(&p, &request("Preken", &["no"])).unwrap();
        let paths: Vec<&str> = f.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["/v/Preken.srt", "/v/Preken (2).mp4"]);
    }

    #[test]
    fn translations_get_their_language_in_the_name() {
        let f = plan(&Project::sample(), &request("P", &["no", "en"])).unwrap();
        assert_eq!(f[1].path, "/v/P.en.srt");
        assert!(plan(&Project::sample(), &request("../P", &["no"])).is_err());
    }
}
