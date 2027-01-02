//! The one ONNX Runtime environment, with telemetry off.

use std::path::Path;
use std::sync::OnceLock;

use ort::environment::Environment;
use ort::session::Session;

use crate::error::{AppError, AppResult};

impl<T> From<ort::Error<T>> for AppError {
    fn from(e: ort::Error<T>) -> Self {
        AppError::Internal(format!("onnx: {e}"))
    }
}

fn environment() -> AppResult<&'static Environment> {
    static ENV: OnceLock<Environment> = OnceLock::new();
    if let Some(e) = ENV.get() {
        return Ok(e);
    }
    let env = ort::init().with_telemetry(false).build()?;
    Ok(ENV.get_or_init(|| env))
}

pub fn open(model: &Path) -> AppResult<Session> {
    // The performance cores. More threads make an M1 Pro slower, not faster.
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().clamp(1, 6));
    Ok(Session::builder(environment()?)?
        .with_intra_threads(threads)?
        .commit_from_file(model)?)
}
