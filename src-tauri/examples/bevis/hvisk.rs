//! Første lytter: Whisper, én bit om gangen.
//!
//! På lange opptak bestemmer Whisper selv hvor neste vindu starter, og NB-Whisper hoppet
//! da over opptil 25 sekunder tale. Her deles lyden ved stille øyeblikk, og hver bit
//! får plass i ett vindu, så ingenting kan hoppes over. Ordlista følger med i hver bit.

use std::path::Path;

use sundayedit_lib::services::asr::AsrOptions;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use super::nemo::{Res, stille_kutt};
use super::tekst::Ord;

pub fn lytt(modell: &Path, pcm: &[f32], sprak: &str, ordliste: &[String]) -> Res<Vec<Ord>> {
    let ctx = WhisperContext::new_with_params(modell, WhisperContextParameters::default())?;
    let mut st = ctx.create_state()?;
    let prompt = AsrOptions {
        priming_terms: ordliste.to_vec(),
        ..Default::default()
    }
    .initial_prompt();
    let mut ut: Vec<Ord> = Vec::new();
    for (a, b) in stille_kutt(pcm, 28.0, 8.0) {
        let start = (a / 16) as i64;
        let mut p = FullParams::new(SamplingStrategy::BeamSearch {
            beam_size: 5,
            patience: 1.0,
        });
        p.set_language(Some(sprak));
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
        // Whisper vil ha minst ett sekund.
        let mut bit = pcm[a..b].to_vec();
        bit.resize(bit.len().max(17_600), 0.0);
        st.full(p, &bit)?;
        for i in 0..st.full_n_segments() {
            let Some(s) = st.get_segment(i) else { continue };
            let tekst = s.to_str_lossy()?.trim().to_string();
            if tekst.is_empty() {
                continue;
            }
            let ps: Vec<f32> = (0..s.n_tokens())
                .filter_map(|j| s.get_token(j))
                .map(|t| t.token_probability().max(1e-6).ln())
                .collect();
            let snitt = (ps.iter().sum::<f32>() / ps.len().max(1) as f32).exp();
            ut.push(Ord::ny(
                &tekst,
                start + s.start_timestamp() * 10,
                (start + s.end_timestamp() * 10).min((b / 16) as i64),
                snitt,
            ));
        }
    }
    Ok(ut)
}
