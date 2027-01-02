//! `.sundayedit` project files. Each one is a SQLite database: writes are atomic and survive a
//! power cut, and `meta.schema_version` says who wrote it.
//!
//! Files from before version 6 (the old video editor) can be opened but are never written to:
//! `load` works on a private copy, and `save` refuses to touch them. Their captions, speakers,
//! style and glossary come along; clips and the timeline do not.

use std::path::Path;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions, SqliteRow};
use sqlx::{Row, SqlitePool};

use crate::error::{AppError, AppResult};
use crate::model::{Caption, ExportConfig, GlossaryTerm, Project};

pub const SCHEMA_VERSION: i64 = 6;

/// A project read from disk, with what the new app keeps elsewhere or cannot use.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    pub project: Project,
    /// Written by the old video editor.
    pub old: bool,
    /// The old file's glossary. It becomes a word list.
    pub glossary: Vec<GlossaryTerm>,
    /// The old file had clips or an edited timeline, which are left behind.
    pub had_editing: bool,
}

async fn connect(path: &Path, create: bool) -> AppResult<SqlitePool> {
    let opts = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(create);
    Ok(SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(opts)
        .await?)
}

async fn stored_version(pool: &SqlitePool) -> Option<i64> {
    let row = sqlx::query("SELECT value FROM meta WHERE key = 'schema_version'")
        .fetch_optional(pool)
        .await
        .ok()??;
    row.get::<String, _>("value").parse().ok()
}

const SCHEMA: [&str; 3] = [
    "CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
    "CREATE TABLE IF NOT EXISTS project (
        id TEXT PRIMARY KEY, name TEXT NOT NULL,
        video_path TEXT NOT NULL, video_content_hash TEXT NOT NULL,
        video_duration_ms INTEGER NOT NULL, video_width INTEGER NOT NULL,
        video_height INTEGER NOT NULL, video_fps REAL NOT NULL,
        audio_wav_path TEXT, language TEXT NOT NULL, context_description TEXT,
        default_style_json TEXT NOT NULL, export_config_json TEXT NOT NULL,
        speakers_json TEXT NOT NULL, questions_json TEXT NOT NULL,
        translations_json TEXT NOT NULL, word_list_id TEXT,
        created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL)",
    "CREATE TABLE IF NOT EXISTS caption (
        id TEXT PRIMARY KEY, position INTEGER NOT NULL,
        start_ms INTEGER NOT NULL, end_ms INTEGER NOT NULL,
        words_json TEXT NOT NULL, speaker_id TEXT, style_id TEXT, notes TEXT,
        ai_generated INTEGER NOT NULL, last_edited_at INTEGER NOT NULL)",
];

/// Save a project, replacing what the file held. All or nothing.
pub async fn save(p: &Project, path: &Path) -> AppResult<()> {
    if path.exists() {
        // «Immutable» leaves no trace: opening an old file normally would already touch it.
        let opts = SqliteConnectOptions::new()
            .filename(path)
            .read_only(true)
            .immutable(true);
        let look = SqlitePoolOptions::new().connect_with(opts).await?;
        let version = stored_version(&look).await;
        look.close().await;
        match version {
            Some(SCHEMA_VERSION) => {}
            Some(v) if v > SCHEMA_VERSION => return Err(too_new(v)),
            _ => {
                return Err(AppError::Validation(
                    "refusing to overwrite a file this version did not write".into(),
                ));
            }
        }
    }
    let pool = connect(path, true).await?;
    let mut tx = pool.begin().await?;
    for sql in SCHEMA {
        sqlx::query(sql).execute(&mut *tx).await?;
    }
    sqlx::query("INSERT OR REPLACE INTO meta (key, value) VALUES ('schema_version', ?1)")
        .bind(SCHEMA_VERSION.to_string())
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM project").execute(&mut *tx).await?;
    sqlx::query(
        "INSERT INTO project (id, name, video_path, video_content_hash, video_duration_ms,
            video_width, video_height, video_fps, audio_wav_path, language, context_description,
            default_style_json, export_config_json, speakers_json, questions_json,
            translations_json, word_list_id, created_at, updated_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19)",
    )
    .bind(&p.id)
    .bind(&p.name)
    .bind(&p.video_path)
    .bind(&p.video_content_hash)
    .bind(p.video_duration_ms)
    .bind(p.video_width)
    .bind(p.video_height)
    .bind(p.video_fps)
    .bind(&p.audio_wav_path)
    .bind(&p.language)
    .bind(&p.context_description)
    .bind(serde_json::to_string(&p.default_style)?)
    .bind(serde_json::to_string(&p.export_config)?)
    .bind(serde_json::to_string(&p.speakers)?)
    .bind(serde_json::to_string(&p.questions)?)
    .bind(serde_json::to_string(&p.translations)?)
    .bind(&p.word_list_id)
    .bind(p.created_at)
    .bind(p.updated_at)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM caption").execute(&mut *tx).await?;
    for (pos, c) in p.captions.iter().enumerate() {
        sqlx::query(
            "INSERT INTO caption (id, position, start_ms, end_ms, words_json, speaker_id,
                style_id, notes, ai_generated, last_edited_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        )
        .bind(&c.id)
        .bind(pos as i64)
        .bind(c.start_ms)
        .bind(c.end_ms)
        .bind(serde_json::to_string(&c.words)?)
        .bind(&c.speaker_id)
        .bind(&c.style_id)
        .bind(&c.notes)
        .bind(c.ai_generated)
        .bind(c.last_edited_at)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    pool.close().await;
    Ok(())
}

fn too_new(file_version: i64) -> AppError {
    AppError::SchemaTooNew {
        file_version,
        supported: SCHEMA_VERSION,
    }
}

/// Read a project. The file itself is never written to, whatever version it is.
pub async fn load(path: &Path) -> AppResult<Loaded> {
    if !path.exists() {
        return Err(AppError::NotFound {
            entity: "project_file",
            id: path.to_string_lossy().to_string(),
        });
    }
    // SQLite may write to a database just by opening it, so read a copy — together with the
    // write-ahead log, which can hold the newest changes of a file that was not closed cleanly.
    let copy = Copy::of(path)?;
    let pool = connect(&copy.0.join("p.sundayedit"), false).await?;
    let loaded = read(&pool).await;
    pool.close().await;
    loaded
}

struct Copy(std::path::PathBuf);

impl Copy {
    fn of(path: &Path) -> AppResult<Self> {
        let dir = std::env::temp_dir().join(format!("sundayedit-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir(&dir)?;
        let copy = Self(dir);
        std::fs::copy(path, copy.0.join("p.sundayedit"))?;
        let mut wal = path.as_os_str().to_owned();
        wal.push("-wal");
        if Path::new(&wal).exists() {
            std::fs::copy(&wal, copy.0.join("p.sundayedit-wal"))?;
        }
        Ok(copy)
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A JSON column that older files may lack or leave empty.
fn json<T: serde::de::DeserializeOwned + Default>(row: &SqliteRow, column: &str) -> AppResult<T> {
    match row.try_get::<Option<String>, _>(column) {
        Ok(Some(s)) => Ok(serde_json::from_str(&s)?),
        _ => Ok(T::default()),
    }
}

async fn read(pool: &SqlitePool) -> AppResult<Loaded> {
    // The very first builds wrote no version.
    let version = stored_version(pool).await.unwrap_or(1);
    if version > SCHEMA_VERSION {
        return Err(too_new(version));
    }
    let row = sqlx::query("SELECT * FROM project LIMIT 1")
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::Validation("project file has no project row".into()))?;
    let mut captions = Vec::new();
    for r in sqlx::query("SELECT * FROM caption ORDER BY position")
        .fetch_all(pool)
        .await?
    {
        captions.push(Caption {
            id: r.get("id"),
            start_ms: r.get("start_ms"),
            end_ms: r.get("end_ms"),
            words: serde_json::from_str(&r.get::<String, _>("words_json"))?,
            speaker_id: r.get("speaker_id"),
            style_id: r.get("style_id"),
            notes: r.get("notes"),
            ai_generated: r.get("ai_generated"),
            last_edited_at: r.get("last_edited_at"),
        });
    }
    let old = version < SCHEMA_VERSION;
    let project = Project {
        id: row.get("id"),
        name: row.get("name"),
        video_path: row.get("video_path"),
        video_content_hash: row.get("video_content_hash"),
        video_duration_ms: row.get("video_duration_ms"),
        video_width: row.get("video_width"),
        video_height: row.get("video_height"),
        video_fps: row.get("video_fps"),
        audio_wav_path: row.get("audio_wav_path"),
        language: row.get("language"),
        default_style: serde_json::from_str(&row.get::<String, _>("default_style_json"))?,
        context_description: row.get("context_description"),
        captions,
        speakers: json(&row, "speakers_json")?,
        export_config: json::<ExportConfig>(&row, "export_config_json")?,
        questions: json(&row, "questions_json")?,
        translations: json(&row, "translations_json")?,
        word_list_id: row.try_get("word_list_id").ok().flatten(),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    };
    let had_editing = old && {
        let clips: Vec<serde_json::Value> = json(&row, "clips_json")?;
        !clips.is_empty() || timeline_was_edited(pool, project.video_duration_ms).await
    };
    Ok(Loaded {
        glossary: json(&row, "glossary_json")?,
        project,
        old,
        had_editing,
    })
}

/// The old app placed every import as one full-length item; anything else is the user's work.
async fn timeline_was_edited(pool: &SqlitePool, duration_ms: i64) -> bool {
    let Ok(items) =
        sqlx::query("SELECT kind, in_ms, out_ms, timeline_start_ms, speed FROM timeline_item")
            .fetch_all(pool)
            .await
    else {
        return false; // Older still: no timeline at all.
    };
    items.len() > 1
        || items.iter().any(|r| {
            r.get::<i64, _>("in_ms") != 0
                || r.get::<i64, _>("timeline_start_ms") != 0
                || r.get::<i64, _>("out_ms") != duration_ms
                || (r.get::<f64, _>("speed") - 1.0).abs() > f64::EPSILON
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Question, QuestionKind, QuestionStatus, Speaker, Translation, Word};

    fn project() -> Project {
        let mut p = Project::sample();
        let mut w = Word::new("kerygma,", 500, 900, 42.0);
        w.place_id = Some("q:0".into());
        p.captions = vec![Caption {
            id: "c1".into(),
            start_ms: 500,
            end_ms: 900,
            words: vec![w],
            speaker_id: Some("s".into()),
            style_id: None,
            notes: None,
            ai_generated: true,
            last_edited_at: 3,
        }];
        p.speakers = vec![Speaker {
            id: "s".into(),
            display_name: "Ingrid".into(),
            color_hex: None,
        }];
        p.questions = vec![Question {
            id: "q".into(),
            kind: QuestionKind::Word,
            place_ids: vec!["q:0".into()],
            speaker_id: None,
            text: "kerygma".into(),
            options: vec![],
            score: 0.7,
            asked: true,
            status: QuestionStatus::Answered("x".into()),
        }];
        p.translations = vec![Translation {
            language: "en".into(),
            lines: vec![],
        }];
        p
    }

    /// A file exactly as v0.9.0 wrote it (schema 5), with one split timeline and one clip.
    async fn old_file(path: &Path) {
        let pool = connect(path, true).await.unwrap();
        for sql in [
            "PRAGMA journal_mode = WAL",
            "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
            "INSERT INTO meta VALUES ('schema_version', '5')",
            "CREATE TABLE project (id TEXT PRIMARY KEY, name TEXT NOT NULL, video_path TEXT NOT NULL,
                video_content_hash TEXT NOT NULL, video_duration_ms INTEGER NOT NULL,
                video_width INTEGER NOT NULL, video_height INTEGER NOT NULL, video_fps REAL NOT NULL,
                audio_wav_path TEXT, language TEXT NOT NULL, default_style_json TEXT NOT NULL,
                context_description TEXT, speakers_json TEXT NOT NULL, glossary_json TEXT NOT NULL,
                clips_json TEXT NOT NULL DEFAULT '[]', talk_summary TEXT, export_config_json TEXT,
                project_meta_json TEXT, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL)",
            "CREATE TABLE caption (id TEXT PRIMARY KEY, position INTEGER NOT NULL,
                start_ms INTEGER NOT NULL, end_ms INTEGER NOT NULL, words_json TEXT NOT NULL,
                speaker_id TEXT, style_id TEXT, notes TEXT, ai_generated INTEGER NOT NULL,
                last_edited_at INTEGER NOT NULL, track_id TEXT)",
            "CREATE TABLE timeline_item (id TEXT PRIMARY KEY, kind TEXT, in_ms INTEGER,
                out_ms INTEGER, timeline_start_ms INTEGER, speed REAL)",
            "INSERT INTO timeline_item VALUES ('a', 'av', 0, 60000, 0, 1.0)",
            r#"INSERT INTO caption VALUES ('c1', 0, 100, 400,
                '[{"text":"nåde","start_ms":100,"end_ms":400,"confidence":80.0,"edited":false,"locked":false,"polished":true,"alternates":[]}]',
                NULL, NULL, NULL, 1, 0, 'trk')"#,
        ] {
            sqlx::query(sql).execute(&pool).await.unwrap();
        }
        let p = Project::sample();
        sqlx::query(
            r#"INSERT INTO project VALUES ('p','Preken','/v.mp4','h',60000,1920,1080,25.0,NULL,'no',?1,
                'Om nåde','[]','[{"id":"g","term":"kerygma","aliases":["kerigma"],"definition":null,"pronunciation_hint":null}]',
                '[]',NULL,'{"format":"srt","burn_in":false,"caption_size_px":24,"caption_color":"white","caption_background":"none","max_chars_per_line":42,"karaoke":{"enabled":true,"style":"highlight"}}','{}',1,2)"#,
        )
        .bind(serde_json::to_string(&p.default_style).unwrap())
        .execute(&pool)
        .await
        .unwrap();
        pool.close().await;
    }

    #[tokio::test]
    async fn a_project_survives_saving_twice_and_loading() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.sundayedit");
        let mut p = project();
        save(&p, &path).await.unwrap();
        p.name = "Nytt navn".into();
        save(&p, &path).await.unwrap();
        let l = load(&path).await.unwrap();
        assert_eq!(l.project, p);
        assert!(!l.old && !l.had_editing);
    }

    #[tokio::test]
    async fn an_old_file_opens_unchanged_and_is_never_written_to() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.sundayedit");
        old_file(&path).await;
        let before = std::fs::read(&path).unwrap();
        let l = load(&path).await.unwrap();
        assert!(l.old);
        assert!(!l.had_editing, "one full-length item is just the import");
        assert_eq!(l.project.captions[0].text(), "nåde");
        assert_eq!(l.glossary[0].term, "kerygma");
        assert!(l.project.export_config.highlight_word, "karaoke was on");
        assert!(save(&l.project, &path).await.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[tokio::test]
    async fn an_edited_timeline_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.sundayedit");
        old_file(&path).await;
        let pool = connect(&path, false).await.unwrap();
        sqlx::query("INSERT INTO timeline_item VALUES ('b', 'av', 0, 100, 0, 1.0)")
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;
        assert!(load(&path).await.unwrap().had_editing);
    }

    #[tokio::test]
    async fn a_file_from_the_future_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new.sundayedit");
        save(&project(), &path).await.unwrap();
        let pool = connect(&path, false).await.unwrap();
        sqlx::query("UPDATE meta SET value = '7'")
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;
        for r in [load(&path).await.map(|_| ()), save(&project(), &path).await] {
            assert_eq!(r.unwrap_err().code(), "schema_too_new");
        }
    }
}
