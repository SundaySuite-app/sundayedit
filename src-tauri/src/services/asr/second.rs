//! Second listener: NeMo transducers (Klang Pianissimo, Parakeet v3) in ONNX Runtime.
//!
//! The decoder follows onnx-asr and Klang's `pianissimo_onnx.py`. We keep our own because we
//! need three things no library gives together: word times, a confidence per word, and the
//! user's word list inside the decoding.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use ort::session::Session;
use ort::value::Tensor;

use super::chunks::{Heard, SAMPLE_RATE, quiet_cuts};
use super::phrase_boost::{Boost, Tokenizer};
use crate::error::{AppError, AppResult};
use crate::services::doubt::HeardWord;
use crate::services::onnx::open;

/// One step out of the encoder: a 10 ms window × 8.
const STEP_MS: f64 = 80.0;
const MAX_PER_STEP: usize = 10;

/// Pianissimo's number for «write Nynorsk».
const NYNORSK: i64 = 104;

enum Decoder {
    /// Decoder and joiner in one file (Pianissimo).
    Joined(Session),
    /// Separate decoder and joiner (Parakeet from sherpa-onnx).
    Split { decoder: Session, joiner: Session },
}

pub struct SecondListener {
    mel: Session,
    encoder: Session,
    /// Turns the encoder's Bokmål into Nynorsk.
    nynorsk: Option<Session>,
    decoder: Decoder,
    vocab: Vec<String>,
    blank: usize,
    boost: Option<Boost>,
}

struct State {
    h: Vec<f32>,
    c: Vec<f32>,
}

impl SecondListener {
    pub fn pianissimo(dir: &Path, nynorsk: bool, word_list: &[String]) -> AppResult<Self> {
        let boost = if word_list.is_empty() {
            None
        } else {
            let tok = Tokenizer::read(&dir.join("tokenizer.model"))?;
            Some(Boost::new(word_list, &tok))
        };
        let mut listener = Self::new(
            open(&dir.join("nemo128.onnx"))?,
            open(&dir.join("encoder-model.int8.onnx"))?,
            Decoder::Joined(open(&dir.join("decoder_joint-model.int8.onnx"))?),
            &dir.join("vocab.txt"),
            boost,
        )?;
        if nynorsk {
            listener.nynorsk = Some(open(&dir.join("prompt.onnx"))?);
        }
        Ok(listener)
    }

    pub fn parakeet(mel: &Path, dir: &Path) -> AppResult<Self> {
        Self::new(
            open(mel)?,
            open(&dir.join("encoder.int8.onnx"))?,
            Decoder::Split {
                decoder: open(&dir.join("decoder.int8.onnx"))?,
                joiner: open(&dir.join("joiner.int8.onnx"))?,
            },
            &dir.join("tokens.txt"),
            None,
        )
    }

    fn new(
        mel: Session,
        encoder: Session,
        decoder: Decoder,
        vocab: &Path,
        boost: Option<Boost>,
    ) -> AppResult<Self> {
        let vocab: Vec<String> = std::fs::read_to_string(vocab)?
            .lines()
            .filter_map(|l| l.rsplit_once(' ').map(|(t, _)| t.to_string()))
            .collect();
        let blank = vocab.len() - 1;
        if vocab[blank] != "<blk>" {
            return Err(AppError::Internal(
                "the vocabulary does not end in <blk>".into(),
            ));
        }
        Ok(Self {
            mel,
            encoder,
            nynorsk: None,
            decoder,
            vocab,
            blank,
            boost,
        })
    }

    /// Transcribe 16 kHz mono `pcm`, going on from `heard`. `after_piece` gets how far it has
    /// come (0..1) and everything heard.
    pub fn listen(
        &mut self,
        pcm: &[f32],
        mut heard: Heard,
        pieces: Option<usize>,
        after_piece: &dyn Fn(f32, &Heard),
        cancel: &AtomicBool,
    ) -> AppResult<Vec<HeardWord>> {
        for (a, b) in quiet_cuts(pcm, 30.0, 7.5)
            .into_iter()
            .take(pieces.unwrap_or(usize::MAX))
            .skip(heard.pieces)
        {
            if cancel.load(Ordering::Relaxed) {
                return Err(AppError::Cancelled);
            }
            let start = a as f64 * 1000.0 / SAMPLE_RATE as f64;
            let end = b as f64 * 1000.0 / SAMPLE_RATE as f64;
            let (enc, dim, t) = self.encode(&pcm[a..b])?;
            let tokens = self.decode(&enc, dim, t)?;
            self.collect_words(&tokens, start, end, &mut heard.words);
            heard.pieces += 1;
            after_piece(b as f32 / pcm.len() as f32, &heard);
        }
        Ok(heard.words)
    }

    /// Returns (states, one row per time step; dimension; number of steps).
    fn encode(&mut self, pcm: &[f32]) -> AppResult<(Vec<f32>, usize, usize)> {
        let n = pcm.len();
        let m = self.mel.run(ort::inputs![
            "waveforms" => Tensor::from_array(([1, n], pcm.to_vec()))?,
            "waveforms_lens" => Tensor::from_array(([1usize], vec![n as i64]))?,
        ])?;
        let (sh, feat) = m["features"].try_extract_tensor::<f32>()?;
        let sh = [1usize, sh[1] as usize, sh[2] as usize];
        let len = m["features_lens"].try_extract_tensor::<i64>()?.1[0];
        let e = self.encoder.run(ort::inputs![
            "audio_signal" => Tensor::from_array((sh, feat.to_vec()))?,
            "length" => Tensor::from_array(([1usize], vec![len]))?,
        ])?;
        let t = e["encoded_lengths"].try_extract_tensor::<i64>()?.1[0] as usize;
        if let Some(prompt) = &mut self.nynorsk {
            let (sh, s) = e["encoder_states"].try_extract_tensor::<f32>()?;
            let sh: Vec<usize> = sh.iter().map(|&x| x as usize).collect();
            let o = prompt.run(ort::inputs![
                "encoder_states" => Tensor::from_array((sh, s.to_vec()))?,
                "prompt_index" => Tensor::from_array(((), vec![NYNORSK]))?,
            ])?;
            // One row per time step already.
            let (sh, d) = o["outputs"].try_extract_tensor::<f32>()?;
            let (time, dim) = (sh[1] as usize, sh[2] as usize);
            let t = t.min(time);
            return Ok((d[..dim * t].to_vec(), dim, t));
        }
        let (sh, d) = e["outputs"].try_extract_tensor::<f32>()?;
        let (dim, time) = (sh[1] as usize, sh[2] as usize);
        let t = t.min(time);
        let mut out = vec![0.0; dim * t];
        for i in 0..t {
            for k in 0..dim {
                out[i * dim + k] = d[k * time + i];
            }
        }
        Ok((out, dim, t))
    }

    fn decode(
        &mut self,
        enc: &[f32],
        dim: usize,
        t_max: usize,
    ) -> AppResult<Vec<(usize, usize, f32)>> {
        let mut st = State {
            h: vec![0.0; 2 * 640],
            c: vec![0.0; 2 * 640],
        };
        let mut out: Vec<(usize, usize, f32)> = Vec::new();
        let (mut t, mut emitted, mut bs) = (0, 0, 0usize);
        while t < t_max {
            let previous = out.last().map_or(self.blank, |x| x.0);
            let (logits, new) = self.step(&enc[t * dim..(t + 1) * dim], dim, previous, &st)?;
            let v = self.blank + 1;
            let mut tok = argmax(&logits[..v]);
            let skip = argmax(&logits[v..]);
            if tok != self.blank {
                if let Some(b) = &self.boost {
                    let (bonus, next) = b.bonus(bs);
                    tok = (0..self.blank)
                        .max_by(|&x, &y| {
                            let p =
                                |i: usize| logits[i] + bonus.get(&i).unwrap_or(&b.otherwise(bs));
                            p(x).total_cmp(&p(y))
                        })
                        .unwrap_or(tok);
                    bs = *next.get(&tok).unwrap_or(&0);
                }
                out.push((tok, t, probability(&logits[..v], tok)));
                st = new;
                emitted += 1;
            }
            if skip > 0 {
                t += skip;
                emitted = 0;
            } else if tok == self.blank || emitted >= MAX_PER_STEP {
                t += 1;
                emitted = 0;
            }
        }
        Ok(out)
    }

    fn step(
        &mut self,
        e: &[f32],
        dim: usize,
        tok: usize,
        st: &State,
    ) -> AppResult<(Vec<f32>, State)> {
        let enc = Tensor::from_array(([1, dim, 1], e.to_vec()))?;
        let target = Tensor::from_array(([1usize, 1], vec![tok as i32]))?;
        let len = Tensor::from_array(([1usize], vec![1i32]))?;
        let h = Tensor::from_array(([2usize, 1, 640], st.h.clone()))?;
        let c = Tensor::from_array(([2usize, 1, 640], st.c.clone()))?;
        match &mut self.decoder {
            Decoder::Joined(s) => {
                let o = s.run(ort::inputs![
                    "encoder_outputs" => enc, "targets" => target, "target_length" => len,
                    "input_states_1" => h, "input_states_2" => c,
                ])?;
                Ok((
                    o["outputs"].try_extract_tensor::<f32>()?.1.to_vec(),
                    State {
                        h: o["output_states_1"].try_extract_tensor::<f32>()?.1.to_vec(),
                        c: o["output_states_2"].try_extract_tensor::<f32>()?.1.to_vec(),
                    },
                ))
            }
            Decoder::Split { decoder, joiner } => {
                let o = decoder.run(ort::inputs![target, len, h, c])?;
                let (sh, d) = o[0].try_extract_tensor::<f32>()?;
                let sh: Vec<usize> = sh.iter().map(|&x| x as usize).collect();
                let d = Tensor::from_array((sh, d.to_vec()))?;
                let new = State {
                    h: o[2].try_extract_tensor::<f32>()?.1.to_vec(),
                    c: o[3].try_extract_tensor::<f32>()?.1.to_vec(),
                };
                let j = joiner.run(ort::inputs![enc, d])?;
                Ok((j[0].try_extract_tensor::<f32>()?.1.to_vec(), new))
            }
        }
    }

    fn collect_words(
        &self,
        tokens: &[(usize, usize, f32)],
        start: f64,
        end: f64,
        out: &mut Vec<HeardWord>,
    ) {
        let first = out.len();
        for &(id, t, p) in tokens {
            let s = &self.vocab[id];
            if s.starts_with("<") && s.ends_with(">") {
                continue;
            }
            let ms = (start + t as f64 * STEP_MS) as i64;
            let new = s.starts_with('▁') || out.len() == first;
            let piece = s.trim_start_matches('▁');
            if new {
                if out.len() > first {
                    let last = out.last_mut().unwrap();
                    last.end_ms = last.end_ms.min(ms);
                }
                out.push(HeardWord::new(piece, ms, ms + 80, p));
            } else {
                let o = out.last_mut().unwrap();
                o.text.push_str(piece);
                o.end_ms = ms + 80;
                // Punctuation must not lower the confidence of the word.
                if piece.chars().any(char::is_alphanumeric) {
                    o.p = o.p.min(p);
                }
            }
        }
        out.retain(|o| !o.text.is_empty());
        if let Some(o) = out.last_mut() {
            o.end_ms = o.end_ms.min(end as i64);
        }
    }
}

fn argmax(x: &[f32]) -> usize {
    x.iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |x| x.0)
}

fn probability(x: &[f32], i: usize) -> f32 {
    let m = x.iter().copied().fold(f32::MIN, f32::max);
    let sum: f32 = x.iter().map(|v| (v - m).exp()).sum();
    (x[i] - m).exp() / sum
}
