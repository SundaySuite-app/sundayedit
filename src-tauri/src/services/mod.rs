//! Business logic. Most of it is pure: a project in, a new project out.

pub mod asr;
pub mod burnin;
pub mod deeplink;
pub mod diarize;
pub mod doubt;
pub mod export;
pub mod find_replace;
pub mod http;
pub mod library;
pub mod llm;
#[cfg(onnx)]
pub mod onnx;
pub mod operations;
pub mod pipeline;
pub mod project_file;
pub mod questions;
pub mod queue;
pub mod translate;
pub mod video;
#[cfg(onnx)]
pub mod voices;
pub mod waveform;
pub mod wordlists;

use std::sync::atomic::{AtomicBool, Ordering};

/// Resolves once `flag` is set. To race against a wait that may not end on its own.
pub async fn cancelled(flag: &AtomicBool) {
    while !flag.load(Ordering::Relaxed) {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}
