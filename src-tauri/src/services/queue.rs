//! The queue: one recording at a time, first come first served.
//!
//! What to do is in the library's database, so it survives a restart. This module only decides
//! what runs now, and stops it when the user — or a translation — needs the machine.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use serde::Serialize;
use tokio::runtime::Handle;
use tokio::sync::{Mutex, Notify};
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::services::library::{Library, Recording, RecordingState, Step};
use crate::services::pipeline::{self, Done, Job, Update};

/// Sent to the UI as things happen.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/bindings/QueueEvent.ts")]
pub enum QueueEvent {
    Recording(Box<Recording>),
    Text { id: String, text: String },
}

type Listen = dyn Fn(&Job, &dyn Fn(Update)) -> AppResult<Done> + Send + Sync;
type Tell = dyn Fn(QueueEvent) + Send + Sync;

struct Running {
    id: String,
    cancel: Arc<AtomicBool>,
}

pub struct Queue {
    pub library: Library,
    models: PathBuf,
    listen: Box<Listen>,
    tell: Box<Tell>,
    wake: Notify,
    running: Mutex<Option<Running>>,
    /// Others that want the machine for themselves right now.
    held: AtomicUsize,
}

/// While this exists, the queue stands still. It goes on when it is dropped.
pub struct Hold(Arc<Queue>);

impl Drop for Hold {
    fn drop(&mut self) {
        self.0.held.fetch_sub(1, Ordering::SeqCst);
        self.0.wake.notify_one();
    }
}

impl Queue {
    pub fn new(library: Library, models: PathBuf, tell: Box<Tell>) -> Arc<Self> {
        Self::with(library, models, tell, Box::new(pipeline::run))
    }

    fn with(library: Library, models: PathBuf, tell: Box<Tell>, listen: Box<Listen>) -> Arc<Self> {
        Arc::new(Self {
            library,
            models,
            listen,
            tell,
            wake: Notify::new(),
            running: Mutex::new(None),
            held: AtomicUsize::new(0),
        })
    }

    /// Work through the queue for as long as the app runs.
    pub async fn work(self: Arc<Self>) {
        loop {
            match self.step().await {
                Ok(true) => {}
                Ok(false) => self.wake.notified().await,
                Err(e) => {
                    tracing::error!("queue: {e}");
                    tokio::time::sleep(Duration::from_secs(5)).await;
                }
            }
        }
    }

    /// Take the next recording, if any, and see it through. Returns whether there was one.
    async fn step(self: &Arc<Self>) -> AppResult<bool> {
        let (recording, cancel) = {
            let mut running = self.running.lock().await;
            if self.held.load(Ordering::SeqCst) > 0 {
                return Ok(false);
            }
            let Some(next) = self
                .library
                .recordings()
                .await?
                .into_iter()
                .find(|r| r.state == RecordingState::Waiting)
            else {
                return Ok(false);
            };
            let cancel = Arc::new(AtomicBool::new(false));
            *running = Some(Running {
                id: next.id.clone(),
                cancel: cancel.clone(),
            });
            (next, cancel)
        };
        let id = recording.id.clone();
        let result = self.listen_to(recording, cancel).await;
        let end = self.finish(&id, result).await;
        *self.running.lock().await = None;
        end?;
        Ok(true)
    }

    async fn listen_to(self: &Arc<Self>, r: Recording, cancel: Arc<AtomicBool>) -> AppResult<Done> {
        let id = r.id.clone();
        // The user may have paused it since we picked it.
        let r = self
            .change(&id, |r| {
                if r.state == RecordingState::Waiting {
                    r.state = RecordingState::Working;
                    r.error = None;
                    r.error_detail = None;
                }
            })
            .await?;
        if r.state != RecordingState::Working {
            return Err(AppError::Cancelled);
        }
        let terms = match &r.settings.word_list_id {
            Some(l) => self.library.terms(l).await?,
            None => vec![],
        };
        let job = Job {
            terms,
            style: self.library.setting("style").await?,
            models: self.models.clone(),
            work: self.library.work_dir(&id),
            cancel,
            recording: r,
        };
        let queue = self.clone();
        let rt = Handle::current();
        tokio::task::spawn_blocking(move || {
            let _awake = KeepAwake::new();
            let on = |u| match u {
                Update::Progress(step, f) => {
                    let _ = rt.block_on(queue.change(&id, |r| {
                        r.step = step;
                        r.progress = f;
                    }));
                }
                Update::Text(text) => (queue.tell)(QueueEvent::Text {
                    id: id.clone(),
                    text,
                }),
            };
            (queue.listen)(&job, &on)
        })
        .await
        .map_err(|e| AppError::Internal(format!("listening stopped: {e}")))?
    }

    async fn finish(&self, id: &str, result: AppResult<Done>) -> AppResult<()> {
        let result = match result {
            Ok(done) => self.keep(done).await,
            Err(e) => Err(e),
        };
        let update = |r: &mut Recording| match &result {
            Ok(()) => {
                r.state = RecordingState::Ready;
                r.step = Step::Questions;
                r.progress = 1.0;
            }
            // Whoever stopped it has said what it should be instead.
            Err(AppError::Cancelled) if r.state != RecordingState::Working => {}
            Err(AppError::Cancelled) => r.state = RecordingState::Waiting,
            Err(e) => {
                tracing::warn!("recording failed: {e}");
                r.state = RecordingState::Failed;
                r.error = Some(e.code().to_string());
                r.error_detail = Some(e.to_string());
            }
        };
        match self.change(id, update).await {
            // Removed by the user while it was being listened to.
            Err(AppError::NotFound { .. }) => Ok(()),
            r => r.map(|_| ()),
        }
    }

    async fn keep(&self, done: Done) -> AppResult<()> {
        self.library.save_project(&done.project).await?;
        if let Some(list) = &done.project.word_list_id {
            for mut t in self.library.terms(list).await? {
                if done.used_terms.contains(&t.term) {
                    t.used += 1;
                    self.library.put_term(list, &t).await?;
                }
            }
        }
        Ok(())
    }

    async fn change(&self, id: &str, f: impl FnOnce(&mut Recording)) -> AppResult<Recording> {
        let r = self.library.update(id, f).await?;
        (self.tell)(QueueEvent::Recording(Box::new(r.clone())));
        Ok(r)
    }

    /// Tell the queue there is something new to do.
    pub fn wake(&self) {
        self.wake.notify_one();
    }

    async fn stop_current(&self, only: Option<&str>) {
        loop {
            match &*self.running.lock().await {
                Some(r) if only.is_none_or(|id| id == r.id) => {
                    r.cancel.store(true, Ordering::Relaxed);
                }
                _ => return,
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    }

    pub async fn pause(&self, id: &str) -> AppResult<Recording> {
        let r = self
            .change(id, |r| {
                if matches!(r.state, RecordingState::Waiting | RecordingState::Working) {
                    r.state = RecordingState::Paused;
                }
            })
            .await?;
        self.stop_current(Some(id)).await;
        Ok(r)
    }

    /// Put a paused, failed or changed recording back in the queue.
    pub async fn resume(&self, id: &str) -> AppResult<Recording> {
        let r = self
            .change(id, |r| {
                r.state = RecordingState::Waiting;
                r.error = None;
                r.error_detail = None;
            })
            .await?;
        self.wake();
        Ok(r)
    }

    pub async fn remove(&self, id: &str) -> AppResult<()> {
        self.pause(id).await?;
        self.library.remove(id).await
    }

    /// Stop listening and keep the machine free until the returned value is dropped. The
    /// recording goes back in the queue and loses at most the piece it was on.
    pub async fn hold(self: &Arc<Self>) -> Hold {
        self.held.fetch_add(1, Ordering::SeqCst);
        let hold = Hold(self.clone());
        self.stop_current(None).await;
        hold
    }
}

/// Keeps the computer from going to sleep while it exists. The screen may still turn off.
struct KeepAwake {
    #[cfg(target_os = "macos")]
    child: Option<std::process::Child>,
}

#[cfg(target_os = "windows")]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetThreadExecutionState(flags: u32) -> u32;
}

impl KeepAwake {
    fn new() -> Self {
        // SAFETY: a plain system call; 0x80000001 is ES_CONTINUOUS | ES_SYSTEM_REQUIRED.
        #[cfg(target_os = "windows")]
        unsafe {
            SetThreadExecutionState(0x8000_0001);
        }
        Self {
            // `-w` ends it with this app, even if the app is killed.
            #[cfg(target_os = "macos")]
            child: std::process::Command::new("/usr/bin/caffeinate")
                .args(["-i", "-w", &std::process::id().to_string()])
                .spawn()
                .ok(),
        }
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        #[cfg(target_os = "macos")]
        if let Some(c) = &mut self.child {
            let _ = c.kill();
            let _ = c.wait();
        }
        // SAFETY: as above; ES_CONTINUOUS alone lifts the request.
        #[cfg(target_os = "windows")]
        unsafe {
            SetThreadExecutionState(0x8000_0000);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Project;
    use crate::services::library::tests::sample;
    use std::sync::Mutex as StdMutex;

    /// A queue whose «listening» takes 10 short pieces and notes which ones it did.
    async fn queue(dir: &std::path::Path, log: Arc<StdMutex<Vec<String>>>) -> Arc<Queue> {
        let library = Library::open(dir).await.unwrap();
        let listen = move |job: &Job, on: &dyn Fn(Update)| {
            std::fs::create_dir_all(&job.work)?;
            let file = job.work.join("n");
            let from: usize = std::fs::read_to_string(&file)
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            for i in from..10 {
                if job.cancel.load(Ordering::Relaxed) {
                    return Err(AppError::Cancelled);
                }
                std::thread::sleep(Duration::from_millis(5));
                log.lock().unwrap().push(format!("{}{i}", job.recording.id));
                std::fs::write(&file, (i + 1).to_string())?;
                on(Update::Progress(Step::First, i as f32 / 10.0));
            }
            if job.recording.source_path == "bad" {
                return Err(AppError::VideoMissing("bad".into()));
            }
            let mut project = Project::sample();
            project.id = job.recording.id.clone();
            Ok(Done {
                project,
                used_terms: Default::default(),
            })
        };
        Queue::with(library, PathBuf::new(), Box::new(|_| {}), Box::new(listen))
    }

    async fn until(q: &Queue, id: &str, state: RecordingState) {
        for _ in 0..400 {
            if q.library.recording(id).await.unwrap().state == state {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("{id} never became {state:?}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn three_files_are_done_in_order_and_one_failure_stops_nobody() {
        let dir = tempfile::tempdir().unwrap();
        let log = Arc::new(StdMutex::new(vec![]));
        let q = queue(dir.path(), log.clone()).await;
        let mut b = sample("b", 2);
        b.source_path = "bad".into();
        for r in [sample("c", 3), b, sample("a", 1)] {
            q.library.put(&r).await.unwrap();
        }
        let worker = tokio::spawn(q.clone().work());
        until(&q, "c", RecordingState::Ready).await;
        assert_eq!(
            q.library.recording("a").await.unwrap().state,
            RecordingState::Ready
        );
        let b = q.library.recording("b").await.unwrap();
        assert_eq!(
            (b.state, b.error.as_deref()),
            (RecordingState::Failed, Some("video_missing"))
        );
        assert_eq!(b.error_detail.as_deref(), Some("video missing at bad"));
        let order: String = log.lock().unwrap().iter().map(|s| &s[..1]).collect();
        assert_eq!(order, "a".repeat(10) + &"b".repeat(10) + &"c".repeat(10));
        worker.abort();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn pausing_and_restarting_loses_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let log = Arc::new(StdMutex::new(vec![]));
        let q = queue(dir.path(), log.clone()).await;
        q.library.put(&sample("a", 1)).await.unwrap();
        let worker = tokio::spawn(q.clone().work());
        until(&q, "a", RecordingState::Working).await;
        q.pause("a").await.unwrap();
        assert_eq!(
            q.library.recording("a").await.unwrap().state,
            RecordingState::Paused
        );
        worker.abort();

        // A new app on the same folder.
        let q = queue(dir.path(), log.clone()).await;
        let worker = tokio::spawn(q.clone().work());
        q.resume("a").await.unwrap();
        until(&q, "a", RecordingState::Ready).await;
        let expected: Vec<String> = (0..10).map(|i| format!("a{i}")).collect();
        assert_eq!(*log.lock().unwrap(), expected, "every piece exactly once");
        worker.abort();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn holding_stops_the_queue_and_letting_go_starts_it_again() {
        let dir = tempfile::tempdir().unwrap();
        let log = Arc::new(StdMutex::new(vec![]));
        let q = queue(dir.path(), log.clone()).await;
        q.library.put(&sample("a", 1)).await.unwrap();
        let worker = tokio::spawn(q.clone().work());
        until(&q, "a", RecordingState::Working).await;
        let hold = q.hold().await;
        let n = log.lock().unwrap().len();
        tokio::time::sleep(Duration::from_millis(60)).await;
        assert_eq!(log.lock().unwrap().len(), n);
        assert_eq!(
            q.library.recording("a").await.unwrap().state,
            RecordingState::Waiting
        );
        drop(hold);
        until(&q, "a", RecordingState::Ready).await;
        worker.abort();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn removing_the_one_being_listened_to_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let q = queue(dir.path(), Arc::default()).await;
        q.library.put(&sample("a", 1)).await.unwrap();
        let worker = tokio::spawn(q.clone().work());
        until(&q, "a", RecordingState::Working).await;
        q.remove("a").await.unwrap();
        assert!(q.library.recordings().await.unwrap().is_empty());
        assert!(!q.library.work_dir("a").exists());
        worker.abort();
    }
}
