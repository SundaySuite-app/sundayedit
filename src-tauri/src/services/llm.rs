//! The local language model: `llama-server` as a process of its own.
//!
//! It listens only on this machine, on a port the system picks, behind a key made for this one
//! run. A separate process because whisper.cpp and llama.cpp carry different versions of the
//! same library, and because its memory is certain to be gone when we are done.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::process::{Child, Command};

use crate::error::{AppError, AppResult};
use crate::services::cancelled;

/// Room for the instructions, one batch of lines and their translations.
const CONTEXT: &str = "8192";
const START_TIMEOUT: Duration = Duration::from_secs(120);

/// Where the running `llama-server` is held, so that it can be killed from outside. When the
/// app exits nothing is dropped, so the process would otherwise go on with the model in memory.
#[derive(Clone, Default)]
pub struct ChildSlot(Arc<Mutex<Option<Child>>>);

impl ChildSlot {
    fn lock(&self) -> MutexGuard<'_, Option<Child>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Kill the server now, whoever is waiting for it.
    pub fn kill(&self) {
        if let Some(child) = self.lock().as_mut() {
            let _ = child.start_kill();
        }
    }
}

pub struct Server {
    /// Killed when this is dropped.
    child: ChildSlot,
    http: reqwest::Client,
    url: String,
    key: String,
}

/// Where the bundled `llama-server` is. Intel Macs have none.
pub fn server_path(resources: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("SUNDAYEDIT_LLAMA") {
        return Some(p.into());
    }
    let name = if cfg!(windows) {
        "llama-server.exe"
    } else {
        "llama-server"
    };
    let arch = std::env::consts::ARCH;
    let path = resources?.join("llama").join(arch).join(name);
    path.is_file().then_some(path)
}

fn internal(e: impl std::fmt::Display) -> AppError {
    AppError::Internal(format!("language model: {e}"))
}

impl Server {
    /// Start the server. The process is put in `child` at once, so it can be killed also while
    /// the model is loading.
    pub async fn start(
        program: &Path,
        model: &Path,
        child: &ChildSlot,
        cancel: &AtomicBool,
    ) -> AppResult<Self> {
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled);
        }
        // Ask the system for a free port, and give it back just before the server takes it.
        let port = std::net::TcpListener::bind("127.0.0.1:0")?
            .local_addr()?
            .port();
        let key = uuid::Uuid::new_v4().simple().to_string();
        let spawned = Command::from(crate::services::video::program(program))
            .arg("-m")
            .arg(model)
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            .args(["-c", CONTEXT, "-np", "1", "--jinja"])
            .args(["--reasoning-budget", "0", "--no-webui"])
            // In the environment, not on the command line, where other users could read it.
            .env("LLAMA_API_KEY", &key)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(internal)?;
        *child.lock() = Some(spawned);
        // From here on, dropping `server` kills the process.
        let server = Self {
            child: child.clone(),
            http: crate::services::http::client(),
            url: format!("http://127.0.0.1:{port}"),
            key,
        };
        let started = Instant::now();
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(AppError::Cancelled);
            }
            let stopped = match server.child.lock().as_mut() {
                Some(c) => c.try_wait()?,
                None => return Err(internal("it is gone")),
            };
            if let Some(status) = stopped {
                return Err(internal(format!("it stopped at once ({status})")));
            }
            let health = server
                .http
                .get(format!("{}/health", server.url))
                .timeout(Duration::from_secs(5))
                .send();
            let health = tokio::select! {
                h = health => h,
                () = cancelled(cancel) => return Err(AppError::Cancelled),
            };
            if health.is_ok_and(|r| r.status().is_success()) {
                return Ok(server);
            }
            if started.elapsed() > START_TIMEOUT {
                return Err(internal("it took too long to start"));
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }

    /// Ask for an answer that must follow `schema`. Gives up as soon as `cancel` is set.
    pub async fn ask(
        &self,
        system: &str,
        user: &str,
        schema: Value,
        cancel: &AtomicBool,
    ) -> AppResult<Value> {
        let body = json!({
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user},
            ],
            "temperature": 0,
            "response_format": {
                "type": "json_schema",
                "json_schema": {"name": "answer", "schema": schema, "strict": true},
            },
            "chat_template_kwargs": {"enable_thinking": false},
        });
        let request = self
            .http
            .post(format!("{}/v1/chat/completions", self.url))
            .bearer_auth(&self.key)
            .json(&body)
            .timeout(Duration::from_secs(300));
        let answer = async {
            request
                .send()
                .await
                .and_then(reqwest::Response::error_for_status)?
                .json::<Value>()
                .await
        };
        let reply = tokio::select! {
            r = answer => r.map_err(internal)?,
            () = cancelled(cancel) => return Err(AppError::Cancelled),
        };
        let text = reply["choices"][0]["message"]["content"]
            .as_str()
            .ok_or_else(|| internal("empty answer"))?;
        Ok(serde_json::from_str(text)?)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // `kill_on_drop` does the killing.
        drop(self.child.lock().take());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in that never answers: it accepts the connection and says nothing.
    #[tokio::test]
    async fn cancel_works_in_the_middle_of_a_request() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Server {
            child: ChildSlot::default(),
            http: crate::services::http::client(),
            url: format!("http://{}", listener.local_addr().unwrap()),
            key: String::new(),
        };
        let cancel = AtomicBool::new(false);
        let stop = async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            cancel.store(true, Ordering::Relaxed);
        };
        let ask = tokio::time::timeout(
            Duration::from_secs(5),
            server.ask("s", "u", json!({}), &cancel),
        );
        let (answer, ()) = tokio::join!(ask, stop);
        assert!(matches!(
            answer.expect("the request went on after cancel"),
            Err(AppError::Cancelled)
        ));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn the_server_can_be_killed_from_outside_while_it_starts() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("llama-server");
        std::fs::write(&program, "#!/bin/sh\nexec sleep 30\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let slot = ChildSlot::default();
        let cancel = AtomicBool::new(false);
        let kill = async {
            while slot.lock().is_none() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            slot.kill();
        };
        let model = dir.path().join("model.gguf");
        let start = tokio::time::timeout(
            Duration::from_secs(5),
            Server::start(&program, &model, &slot, &cancel),
        );
        let (started, ()) = tokio::join!(start, kill);
        let error = started.expect("the process was not killed").err().unwrap();
        assert!(error.to_string().contains("stopped at once"), "{error}");
        assert!(slot.lock().is_none());
    }
}
