//! First listener: Whisper, one quiet-cut piece at a time.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use super::AsrOptions;
use super::chunks::{SAMPLE_RATE, WHISPER_PIECE_S, quiet_cuts};
use crate::error::{AppError, AppResult};
use crate::services::doubt::HeardWord;

fn internal(what: &str, e: impl std::fmt::Display) -> AppError {
    AppError::Internal(format!("{what}: {e}"))
}

/// Transcribe 16 kHz mono `pcm`. `progress` gets 0..1 after each piece. Raising `cancel` stops
/// the run inside the current piece.
pub fn listen(
    model: &Path,
    pcm: &[f32],
    opts: &AsrOptions,
    progress: &dyn Fn(f32),
    cancel: &Arc<AtomicBool>,
) -> AppResult<Vec<HeardWord>> {
    let ctx = WhisperContext::new_with_params(model, WhisperContextParameters::default())
        .map_err(|e| internal("failed to load the speech model", e))?;
    let mut state = ctx
        .create_state()
        .map_err(|e| internal("whisper state", e))?;
    // The word list goes with every piece, so a name is known in minute 50 too.
    let prompt = opts.initial_prompt();
    let per_ms = SAMPLE_RATE / 1000;
    let mut out: Vec<HeardWord> = Vec::new();
    for (a, b) in quiet_cuts(pcm, WHISPER_PIECE_S, 8.0) {
        let start_ms = (a / per_ms) as i64;
        let end_ms = (b / per_ms) as i64;
        let mut p = FullParams::new(SamplingStrategy::BeamSearch {
            beam_size: opts.beam_size,
            patience: 1.0,
        });
        p.set_language(Some(&opts.language));
        p.set_token_timestamps(true);
        p.set_max_len(1);
        p.set_split_on_word(true);
        p.set_no_context(true);
        p.set_single_segment(true);
        p.set_print_progress(false);
        p.set_print_realtime(false);
        if let Some(t) = &prompt {
            p.set_initial_prompt(t);
        }
        // UPSTREAM BUG (whisper-rs ≤0.16): the C trampoline casts user_data to
        // `Box<dyn FnMut() -> bool>` whatever closure type it was given, so only an
        // already-boxed closure is sound. Don't simplify this to a bare closure.
        let flag = cancel.clone();
        let abort: Box<dyn FnMut() -> bool> = Box::new(move || flag.load(Ordering::Relaxed));
        p.set_abort_callback_safe(abort);

        // Whisper wants at least one second.
        let mut piece = pcm[a..b].to_vec();
        piece.resize(piece.len().max(SAMPLE_RATE * 11 / 10), 0.0);
        let run = state.full(p, &piece);
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled);
        }
        run.map_err(|e| internal("whisper transcribe", e))?;

        for i in 0..state.full_n_segments() {
            let Some(s) = state.get_segment(i) else {
                continue;
            };
            let text = s
                .to_str_lossy()
                .map_err(|e| internal("segment text", e))?
                .trim()
                .to_string();
            if text.is_empty() {
                continue;
            }
            let logs: Vec<f32> = (0..s.n_tokens())
                .filter_map(|j| s.get_token(j))
                .map(|t| t.token_probability().max(1e-6).ln())
                .collect();
            let p = (logs.iter().sum::<f32>() / logs.len().max(1) as f32).exp();
            out.push(HeardWord::new(
                text,
                (start_ms + s.start_timestamp() * 10).min(end_ms),
                (start_ms + s.end_timestamp() * 10).min(end_ms),
                p,
            ));
        }
        progress(b as f32 / pcm.len() as f32);
    }
    Ok(out)
}
