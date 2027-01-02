//! What the UI can ask for. Thin: the work is in `services`.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::services::llm::ChildSlot;
use crate::services::queue::Queue;

pub mod account;
pub mod deeplink;
pub mod edit;
pub mod export;
pub mod models;
pub mod recordings;
pub mod translate;
pub mod wordlists;

/// Everything the commands share.
pub struct App {
    pub queue: Arc<Queue>,
    pub models: PathBuf,
    pub resources: Option<PathBuf>,
    pub download: Job,
    pub export: Job,
    pub translation: Job,
    /// The translation program while it runs.
    pub llama: ChildSlot,
}

/// A job there can be only one of, which the user can stop.
#[derive(Default)]
pub struct Job {
    cancel: Arc<AtomicBool>,
    busy: tokio::sync::Mutex<()>,
}

impl Job {
    /// Wait for a job already running, then start with a clean stop flag.
    async fn start(&self) -> (tokio::sync::MutexGuard<'_, ()>, Arc<AtomicBool>) {
        let guard = self.busy.lock().await;
        self.cancel
            .store(false, std::sync::atomic::Ordering::Relaxed);
        (guard, self.cancel.clone())
    }

    pub fn stop(&self) {
        self.cancel
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn is_busy(&self) -> bool {
        self.busy.try_lock().is_err()
    }
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// Run slow, blocking work without holding up the app.
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> crate::error::AppResult<T> + Send + 'static,
) -> crate::error::AppResult<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| crate::error::AppError::Internal(e.to_string()))?
}
