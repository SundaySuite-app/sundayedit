//! The local language model: `llama-server` as a process of its own.
//!
//! It listens only on this machine, on a port the system picks, behind a key made for this one
//! run. A separate process because whisper.cpp and llama.cpp carry different versions of the
//! same library, and because its memory is certain to be gone when we are done.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::process::{Child, Command};

use crate::error::{AppError, AppResult};

/// Room for the instructions, one batch of lines and their translations.
const CONTEXT: &str = "8192";
const START_TIMEOUT: Duration = Duration::from_secs(120);

pub struct Server {
    /// Killed when this is dropped.
    _child: Child,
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
    pub async fn start(program: &Path, model: &Path) -> AppResult<Self> {
        // Ask the system for a free port, and give it back just before the server takes it.
        let port = std::net::TcpListener::bind("127.0.0.1:0")?
            .local_addr()?
            .port();
        let key = uuid::Uuid::new_v4().simple().to_string();
        let mut child = Command::from(crate::services::video::program(program))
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
        let http = crate::services::http::client();
        let url = format!("http://127.0.0.1:{port}");
        let started = Instant::now();
        loop {
            if let Some(status) = child.try_wait()? {
                return Err(internal(format!("it stopped at once ({status})")));
            }
            let health = http.get(format!("{url}/health")).send().await;
            if health.is_ok_and(|r| r.status().is_success()) {
                break;
            }
            if started.elapsed() > START_TIMEOUT {
                return Err(internal("it took too long to start"));
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        Ok(Self {
            _child: child,
            http,
            url,
            key,
        })
    }

    /// Ask for an answer that must follow `schema`.
    pub async fn ask(&self, system: &str, user: &str, schema: Value) -> AppResult<Value> {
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
        let reply: Value = self
            .http
            .post(format!("{}/v1/chat/completions", self.url))
            .bearer_auth(&self.key)
            .json(&body)
            .timeout(Duration::from_secs(300))
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(internal)?
            .json()
            .await
            .map_err(internal)?;
        let text = reply["choices"][0]["message"]["content"]
            .as_str()
            .ok_or_else(|| internal("empty answer"))?;
        Ok(serde_json::from_str(text)?)
    }
}
