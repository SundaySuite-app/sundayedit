//! The app's own database: the user's recordings (which is also the queue), word lists and
//! defaults. One SQLite file in the app's data folder; the projects themselves are separate
//! files next to it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteRow};
use sqlx::{ConnectOptions, Connection, Row, SqlitePool};
use tokio::sync::Mutex;
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::model::Project;
use crate::services::project_file;
use crate::services::wordlists::{Term, WordList};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/RecordingState.ts")]
pub enum RecordingState {
    Waiting,
    Working,
    Paused,
    Ready,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/Step.ts")]
pub enum Step {
    Prepare,
    First,
    Second,
    Speakers,
    Questions,
}

/// One recording in the app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/Recording.ts")]
pub struct Recording {
    pub id: String,
    pub name: String,
    pub source_path: String,
    pub has_video: bool,
    #[ts(type = "number")]
    pub duration_ms: i64,
    #[serde(flatten)]
    #[ts(flatten)]
    pub settings: RecordingSettings,
    pub state: RecordingState,
    pub step: Step,
    /// 0..1 within the step.
    pub progress: f32,
    /// Questions not yet answered.
    pub open_questions: u32,
    /// File types exported so far.
    pub exported: Vec<String>,
    pub error: Option<String>,
    /// What went wrong, in the engine's own words.
    #[serde(default)]
    pub error_detail: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
}

/// What the user chooses for a recording before it is listened to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/RecordingSettings.ts")]
pub struct RecordingSettings {
    /// "no", "nn" or "en".
    pub language: String,
    pub word_list_id: Option<String>,
    pub topic: String,
    pub split_speakers: bool,
    /// The app that sent the recording here and wants the captions back.
    #[serde(default)]
    pub return_to: Option<String>,
}

#[derive(Clone)]
pub struct Library {
    pool: SqlitePool,
    dir: PathBuf,
    changing: Arc<Mutex<()>>,
}

const SCHEMA: [&str; 4] = [
    "CREATE TABLE IF NOT EXISTS recording (
        id TEXT PRIMARY KEY, name TEXT NOT NULL, source_path TEXT NOT NULL,
        has_video INTEGER NOT NULL, duration_ms INTEGER NOT NULL, settings TEXT NOT NULL,
        state TEXT NOT NULL, step TEXT NOT NULL, progress REAL NOT NULL,
        open_questions INTEGER NOT NULL, exported TEXT NOT NULL, error TEXT,
        created_at INTEGER NOT NULL)",
    "CREATE TABLE IF NOT EXISTS word_list (id TEXT PRIMARY KEY, name TEXT NOT NULL)",
    "CREATE TABLE IF NOT EXISTS term (
        id TEXT PRIMARY KEY,
        list_id TEXT NOT NULL REFERENCES word_list(id) ON DELETE CASCADE,
        term TEXT NOT NULL, aliases TEXT NOT NULL, confirmed INTEGER NOT NULL,
        used INTEGER NOT NULL)",
    "CREATE TABLE IF NOT EXISTS setting (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
];

async fn migrate(opts: &SqliteConnectOptions) -> AppResult<()> {
    let mut db = opts.connect().await?;
    for sql in SCHEMA {
        sqlx::query(sql).execute(&mut db).await?;
    }
    // Added after the table was first made. Last, so the order of columns is the same in old
    // and new libraries.
    let has_detail =
        sqlx::query("SELECT 1 FROM pragma_table_info('recording') WHERE name = 'error_detail'")
            .fetch_optional(&mut db)
            .await?;
    if has_detail.is_none() {
        sqlx::query("ALTER TABLE recording ADD COLUMN error_detail TEXT")
            .execute(&mut db)
            .await?;
    }
    db.close().await?;
    Ok(())
}

fn code<T: Serialize>(v: &T) -> AppResult<String> {
    Ok(serde_json::to_string(v)?)
}

fn read<T: serde::de::DeserializeOwned>(r: &SqliteRow, column: &str) -> AppResult<T> {
    Ok(serde_json::from_str(&r.get::<String, _>(column))?)
}

fn recording(r: &SqliteRow) -> AppResult<Recording> {
    Ok(Recording {
        id: r.get("id"),
        name: r.get("name"),
        source_path: r.get("source_path"),
        has_video: r.get("has_video"),
        duration_ms: r.get("duration_ms"),
        settings: read(r, "settings")?,
        state: read(r, "state")?,
        step: read(r, "step")?,
        progress: r.get("progress"),
        open_questions: r.get("open_questions"),
        exported: read(r, "exported")?,
        error: r.get("error"),
        error_detail: r.get("error_detail"),
        created_at: r.get("created_at"),
    })
}

fn term(r: &SqliteRow) -> AppResult<Term> {
    Ok(Term {
        id: r.get("id"),
        term: r.get("term"),
        aliases: read(r, "aliases")?,
        confirmed: r.get("confirmed"),
        used: r.get("used"),
    })
}

impl Library {
    /// Open the library in `dir`. Work that was cut off is put back in the queue.
    pub async fn open(dir: &Path) -> AppResult<Self> {
        std::fs::create_dir_all(dir.join("projects"))?;
        let opts = SqliteConnectOptions::new()
            .filename(dir.join("library.db"))
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal);
        // The tables are made on a connection of its own, closed before the pool opens: a
        // connection that saw the table before a column was added can give rows of the old
        // shape to sqlx, which panics on them.
        migrate(&opts).await?;
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(opts)
            .await?;
        sqlx::query("UPDATE recording SET state = ?1 WHERE state = ?2")
            .bind(code(&RecordingState::Waiting)?)
            .bind(code(&RecordingState::Working)?)
            .execute(&pool)
            .await?;
        Ok(Self {
            pool,
            dir: dir.to_path_buf(),
            changing: Arc::default(),
        })
    }

    /// Audio, waveform and half-finished listening for one recording.
    pub fn work_dir(&self, id: &str) -> PathBuf {
        self.dir.join("work").join(id)
    }

    fn project_path(&self, id: &str) -> PathBuf {
        self.dir.join("projects").join(format!("{id}.sundayedit"))
    }

    pub fn models_dir(&self) -> PathBuf {
        self.dir.join("models")
    }

    // ── Recordings ──────────────────────────────────────────────────────────

    pub async fn recordings(&self) -> AppResult<Vec<Recording>> {
        sqlx::query("SELECT * FROM recording ORDER BY created_at, id")
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(recording)
            .collect()
    }

    pub async fn recording(&self, id: &str) -> AppResult<Recording> {
        let r = sqlx::query("SELECT * FROM recording WHERE id = ?1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| AppError::NotFound {
                entity: "recording",
                id: id.to_string(),
            })?;
        recording(&r)
    }

    /// Add or replace a recording.
    pub async fn put(&self, r: &Recording) -> AppResult<()> {
        sqlx::query(
            "INSERT OR REPLACE INTO recording VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
        )
        .bind(&r.id)
        .bind(&r.name)
        .bind(&r.source_path)
        .bind(r.has_video)
        .bind(r.duration_ms)
        .bind(code(&r.settings)?)
        .bind(code(&r.state)?)
        .bind(code(&r.step)?)
        .bind(r.progress)
        .bind(r.open_questions)
        .bind(code(&r.exported)?)
        .bind(&r.error)
        .bind(r.created_at)
        .bind(&r.error_detail)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Change a recording. Changes from the queue and the user never overwrite each other.
    pub async fn update(&self, id: &str, f: impl FnOnce(&mut Recording)) -> AppResult<Recording> {
        let _one_at_a_time = self.changing.lock().await;
        let mut r = self.recording(id).await?;
        f(&mut r);
        self.put(&r).await?;
        Ok(r)
    }

    /// Remove a recording from the app: its project and working files, never the source file.
    pub async fn remove(&self, id: &str) -> AppResult<()> {
        let _one_at_a_time = self.changing.lock().await;
        self.recording(id).await?;
        sqlx::query("DELETE FROM recording WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        let _ = std::fs::remove_dir_all(self.work_dir(id));
        let _ = std::fs::remove_file(self.project_path(id));
        Ok(())
    }

    pub async fn project(&self, id: &str) -> AppResult<Project> {
        Ok(project_file::load(&self.project_path(id)).await?.project)
    }

    /// Save the project and keep the recording's question count in step with it.
    pub async fn save_project(&self, p: &Project) -> AppResult<Recording> {
        self.recording(&p.id).await?;
        project_file::save(p, &self.project_path(&p.id)).await?;
        self.update(&p.id, |r| {
            r.open_questions = p.open_questions();
            r.source_path = p.video_path.clone();
            r.name = p.name.clone();
        })
        .await
    }

    // ── Word lists ──────────────────────────────────────────────────────────

    pub async fn word_lists(&self) -> AppResult<Vec<WordList>> {
        let mut out = Vec::new();
        for l in sqlx::query("SELECT * FROM word_list ORDER BY rowid")
            .fetch_all(&self.pool)
            .await?
        {
            let id: String = l.get("id");
            out.push(WordList {
                terms: self.terms(&id).await?,
                name: l.get("name"),
                id,
            });
        }
        Ok(out)
    }

    pub async fn terms(&self, list_id: &str) -> AppResult<Vec<Term>> {
        sqlx::query("SELECT * FROM term WHERE list_id = ?1 ORDER BY rowid")
            .bind(list_id)
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(term)
            .collect()
    }

    /// Add a word list or change its name.
    pub async fn put_word_list(&self, id: &str, name: &str) -> AppResult<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::Validation("a word list needs a name".into()));
        }
        sqlx::query(
            "INSERT INTO word_list (id, name) VALUES (?1, ?2)
             ON CONFLICT (id) DO UPDATE SET name = ?2",
        )
        .bind(id)
        .bind(name)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn remove_word_list(&self, id: &str) -> AppResult<()> {
        sqlx::query("DELETE FROM word_list WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn put_term(&self, list_id: &str, t: &Term) -> AppResult<()> {
        if t.term.trim().is_empty() {
            return Err(AppError::Validation("a word cannot be empty".into()));
        }
        sqlx::query(
            "INSERT INTO term (id, list_id, term, aliases, confirmed, used)
             VALUES (?1,?2,?3,?4,?5,?6)
             ON CONFLICT (id) DO UPDATE SET term = ?3, aliases = ?4, confirmed = ?5, used = ?6",
        )
        .bind(&t.id)
        .bind(list_id)
        .bind(t.term.trim())
        .bind(code(&t.aliases)?)
        .bind(t.confirmed)
        .bind(t.used)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn remove_term(&self, id: &str) -> AppResult<()> {
        sqlx::query("DELETE FROM term WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ── Defaults ────────────────────────────────────────────────────────────

    pub async fn setting<T: serde::de::DeserializeOwned>(&self, key: &str) -> AppResult<Option<T>> {
        let row = sqlx::query("SELECT value FROM setting WHERE key = ?1")
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        row.map(|r| read(&r, "value")).transpose()
    }

    pub async fn set_setting<T: Serialize>(&self, key: &str, value: &T) -> AppResult<()> {
        sqlx::query("INSERT OR REPLACE INTO setting VALUES (?1, ?2)")
            .bind(key)
            .bind(code(value)?)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample(id: &str, created_at: i64) -> Recording {
        Recording {
            id: id.into(),
            name: id.into(),
            source_path: "/v.mp4".into(),
            has_video: true,
            duration_ms: 1000,
            settings: RecordingSettings {
                language: "no".into(),
                word_list_id: None,
                topic: String::new(),
                split_speakers: true,
                return_to: None,
            },
            state: RecordingState::Waiting,
            step: Step::Prepare,
            progress: 0.0,
            open_questions: 0,
            exported: vec![],
            error: None,
            error_detail: None,
            created_at,
        }
    }

    #[tokio::test]
    async fn interrupted_work_goes_back_in_the_queue_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let lib = Library::open(dir.path()).await.unwrap();
        let mut a = sample("a", 1);
        a.state = RecordingState::Working;
        a.step = Step::Second;
        let mut b = sample("b", 2);
        b.state = RecordingState::Paused;
        lib.put(&a).await.unwrap();
        lib.put(&b).await.unwrap();
        lib.pool.close().await;
        let r = Library::open(dir.path())
            .await
            .unwrap()
            .recordings()
            .await
            .unwrap();
        assert_eq!(r[0].state, RecordingState::Waiting);
        assert_eq!(r[0].step, Step::Second);
        assert_eq!(r[1].state, RecordingState::Paused);
    }

    #[tokio::test]
    async fn a_library_from_before_the_error_message_is_still_read() {
        let dir = tempfile::tempdir().unwrap();
        let lib = Library::open(dir.path()).await.unwrap();
        let mut a = sample("a", 1);
        a.state = RecordingState::Failed;
        a.error = Some("internal".into());
        lib.put(&a).await.unwrap();
        sqlx::query("ALTER TABLE recording DROP COLUMN error_detail")
            .execute(&lib.pool)
            .await
            .unwrap();
        lib.pool.close().await;
        let lib = Library::open(dir.path()).await.unwrap();
        assert_eq!(lib.recording("a").await.unwrap(), a);
    }

    #[tokio::test]
    async fn saving_a_project_updates_its_recording() {
        let dir = tempfile::tempdir().unwrap();
        let lib = Library::open(dir.path()).await.unwrap();
        lib.put(&sample("p", 1)).await.unwrap();
        let mut p = Project::sample();
        p.name = "Preken".into();
        lib.save_project(&p).await.unwrap();
        assert_eq!(lib.recording("p").await.unwrap().name, "Preken");
        assert_eq!(lib.project("p").await.unwrap(), p);
        lib.remove("p").await.unwrap();
        assert!(lib.project("p").await.is_err());
    }

    #[tokio::test]
    async fn deleting_a_word_list_deletes_its_words() {
        let dir = tempfile::tempdir().unwrap();
        let lib = Library::open(dir.path()).await.unwrap();
        lib.put_word_list("l", " Menigheten ").await.unwrap();
        let mut t = Term {
            id: "t".into(),
            term: "kerygma".into(),
            aliases: vec!["kerigma".into()],
            confirmed: false,
            used: 1,
        };
        lib.put_term("l", &t).await.unwrap();
        t.confirmed = true;
        lib.put_term("l", &t).await.unwrap();
        lib.put_word_list("l", "Kirka").await.unwrap();
        let l = lib.word_lists().await.unwrap();
        assert_eq!((l[0].name.as_str(), &l[0].terms), ("Kirka", &vec![t]));
        lib.remove_word_list("l").await.unwrap();
        assert!(lib.terms("l").await.unwrap().is_empty());
    }
}
