//! Andre lytter: NeMo-transducere (Klang Pianissimo, Parakeet v3) i ONNX Runtime.
//!
//! Dekoderen er skrevet etter onnx-asr og Klangs `pianissimo_onnx.py`. Vi har den selv
//! fordi vi trenger tre ting ferdige biblioteker ikke gir samlet: ordtider, sikkerhet per
//! ord, og ordlista inn i selve dekodingen.

use std::path::Path;

use ort::environment::Environment;
use ort::session::Session;
use ort::value::Tensor;

use super::ordliste::{Boost, Tokenizer};
use super::tekst::Ord;

pub type Res<T> = Result<T, Box<dyn std::error::Error>>;

const SR: usize = 16_000;
/// Ett steg ut av enkoderen: 10 ms vindu × 8.
const STEG_MS: f64 = 80.0;
const MAKS_PER_STEG: usize = 10;

enum Dekoder {
    /// Dekoder og joiner i én fil (Pianissimo).
    Samlet(Session),
    /// Egen dekoder og joiner (Parakeet fra sherpa-onnx).
    Delt { dekoder: Session, joiner: Session },
}

pub struct Nemo {
    mel: Session,
    enkoder: Session,
    dekoder: Dekoder,
    vokab: Vec<String>,
    blank: usize,
    boost: Option<Boost>,
}

struct Tilstand {
    h: Vec<f32>,
    c: Vec<f32>,
}

fn aapne(env: &Environment, p: &Path) -> Res<Session> {
    let b = Session::builder(env)?;
    // Ytelseskjernene. Flere tråder gjør M1 Pro tregere, ikke raskere.
    let mut b = b.with_intra_threads(6).map_err(|e| e.to_string())?;
    Ok(b.commit_from_file(p)?)
}

impl Nemo {
    pub fn pianissimo(env: &Environment, mappe: &Path, ordliste: &[String]) -> Res<Self> {
        let boost = if ordliste.is_empty() {
            None
        } else {
            let tok = Tokenizer::les(&mappe.join("tokenizer.model"))?;
            Some(Boost::ny(ordliste, &tok))
        };
        Self::ny(
            aapne(env, &mappe.join("nemo128.onnx"))?,
            aapne(env, &mappe.join("encoder-model.int8.onnx"))?,
            Dekoder::Samlet(aapne(env, &mappe.join("decoder_joint-model.int8.onnx"))?),
            &mappe.join("vocab.txt"),
            boost,
        )
    }

    pub fn parakeet(env: &Environment, mel: &Path, mappe: &Path) -> Res<Self> {
        Self::ny(
            aapne(env, mel)?,
            aapne(env, &mappe.join("encoder.int8.onnx"))?,
            Dekoder::Delt {
                dekoder: aapne(env, &mappe.join("decoder.int8.onnx"))?,
                joiner: aapne(env, &mappe.join("joiner.int8.onnx"))?,
            },
            &mappe.join("tokens.txt"),
            None,
        )
    }

    fn ny(
        mel: Session,
        enkoder: Session,
        dekoder: Dekoder,
        vokab: &Path,
        boost: Option<Boost>,
    ) -> Res<Self> {
        let vokab: Vec<String> = std::fs::read_to_string(vokab)?
            .lines()
            .filter_map(|l| l.rsplit_once(' ').map(|(t, _)| t.to_string()))
            .collect();
        let blank = vokab.len() - 1;
        if vokab[blank] != "<blk>" {
            return Err("ventet <blk> sist i vokabularet".into());
        }
        Ok(Self {
            mel,
            enkoder,
            dekoder,
            vokab,
            blank,
            boost,
        })
    }

    pub fn lytt(&mut self, lyd: &[f32]) -> Res<Vec<Ord>> {
        let mut ut = Vec::new();
        for (a, b) in stille_kutt(lyd, 30.0, 7.5) {
            let start = a as f64 * 1000.0 / SR as f64;
            let slutt = b as f64 * 1000.0 / SR as f64;
            let (enc, dim, t) = self.enkod(&lyd[a..b])?;
            let tokens = self.dekod(&enc, dim, t)?;
            self.til_ord(&tokens, start, slutt, &mut ut);
        }
        Ok(ut)
    }

    /// Returnerer (tilstander radvis per tidssteg, dimensjon, antall steg).
    fn enkod(&mut self, lyd: &[f32]) -> Res<(Vec<f32>, usize, usize)> {
        let n = lyd.len();
        let m = self.mel.run(ort::inputs![
            "waveforms" => Tensor::from_array(([1, n], lyd.to_vec()))?,
            "waveforms_lens" => Tensor::from_array(([1usize], vec![n as i64]))?,
        ])?;
        let (sh, feat) = m["features"].try_extract_tensor::<f32>()?;
        let sh = [1usize, sh[1] as usize, sh[2] as usize];
        let len = m["features_lens"].try_extract_tensor::<i64>()?.1[0];
        let e = self.enkoder.run(ort::inputs![
            "audio_signal" => Tensor::from_array((sh, feat.to_vec()))?,
            "length" => Tensor::from_array(([1usize], vec![len]))?,
        ])?;
        let (sh, d) = e["outputs"].try_extract_tensor::<f32>()?;
        let (dim, tid) = (sh[1] as usize, sh[2] as usize);
        let t = (e["encoded_lengths"].try_extract_tensor::<i64>()?.1[0] as usize).min(tid);
        let mut ut = vec![0.0; dim * t];
        for i in 0..t {
            for k in 0..dim {
                ut[i * dim + k] = d[k * tid + i];
            }
        }
        Ok((ut, dim, t))
    }

    fn dekod(&mut self, enc: &[f32], dim: usize, t_maks: usize) -> Res<Vec<(usize, usize, f32)>> {
        let mut st = Tilstand {
            h: vec![0.0; 2 * 640],
            c: vec![0.0; 2 * 640],
        };
        let mut ut: Vec<(usize, usize, f32)> = Vec::new();
        let (mut t, mut paa_steget, mut bs) = (0, 0, 0usize);
        while t < t_maks {
            let forrige = ut.last().map_or(self.blank, |x| x.0);
            let (logits, ny) = self.steg(&enc[t * dim..(t + 1) * dim], dim, forrige, &st)?;
            let v = self.blank + 1;
            let mut tok = argmax(&logits[..v]);
            let hopp = argmax(&logits[v..]);
            if tok != self.blank {
                if let Some(b) = &self.boost {
                    let (bonus, neste) = b.poeng(bs);
                    tok = (0..self.blank)
                        .max_by(|&x, &y| {
                            let p = |i: usize| logits[i] + bonus.get(&i).unwrap_or(&b.ellers(bs));
                            p(x).total_cmp(&p(y))
                        })
                        .unwrap_or(tok);
                    bs = *neste.get(&tok).unwrap_or(&0);
                }
                ut.push((tok, t, sannsynlighet(&logits[..v], tok)));
                st = ny;
                paa_steget += 1;
            }
            if hopp > 0 {
                t += hopp;
                paa_steget = 0;
            } else if tok == self.blank || paa_steget >= MAKS_PER_STEG {
                t += 1;
                paa_steget = 0;
            }
        }
        Ok(ut)
    }

    fn steg(
        &mut self,
        e: &[f32],
        dim: usize,
        tok: usize,
        st: &Tilstand,
    ) -> Res<(Vec<f32>, Tilstand)> {
        let enc = Tensor::from_array(([1, dim, 1], e.to_vec()))?;
        let maal = Tensor::from_array(([1usize, 1], vec![tok as i32]))?;
        let len = Tensor::from_array(([1usize], vec![1i32]))?;
        let h = Tensor::from_array(([2usize, 1, 640], st.h.clone()))?;
        let c = Tensor::from_array(([2usize, 1, 640], st.c.clone()))?;
        match &mut self.dekoder {
            Dekoder::Samlet(s) => {
                let o = s.run(ort::inputs![
                    "encoder_outputs" => enc, "targets" => maal, "target_length" => len,
                    "input_states_1" => h, "input_states_2" => c,
                ])?;
                Ok((
                    o["outputs"].try_extract_tensor::<f32>()?.1.to_vec(),
                    Tilstand {
                        h: o["output_states_1"].try_extract_tensor::<f32>()?.1.to_vec(),
                        c: o["output_states_2"].try_extract_tensor::<f32>()?.1.to_vec(),
                    },
                ))
            }
            Dekoder::Delt { dekoder, joiner } => {
                let o = dekoder.run(ort::inputs![maal, len, h, c])?;
                let (sh, d) = o[0].try_extract_tensor::<f32>()?;
                let sh: Vec<usize> = sh.iter().map(|&x| x as usize).collect();
                let d = Tensor::from_array((sh, d.to_vec()))?;
                let ny = Tilstand {
                    h: o[2].try_extract_tensor::<f32>()?.1.to_vec(),
                    c: o[3].try_extract_tensor::<f32>()?.1.to_vec(),
                };
                let j = joiner.run(ort::inputs![enc, d])?;
                Ok((j[0].try_extract_tensor::<f32>()?.1.to_vec(), ny))
            }
        }
    }

    fn til_ord(&self, tokens: &[(usize, usize, f32)], start: f64, slutt: f64, ut: &mut Vec<Ord>) {
        let fra = ut.len();
        for &(id, t, p) in tokens {
            let s = &self.vokab[id];
            if s.starts_with("<") && s.ends_with(">") {
                continue;
            }
            let ms = (start + t as f64 * STEG_MS) as i64;
            let ny = s.starts_with('▁') || ut.len() == fra;
            let rein = s.trim_start_matches('▁');
            if ny {
                if ut.len() > fra {
                    let siste = ut.last_mut().unwrap();
                    siste.slutt_ms = siste.slutt_ms.min(ms);
                }
                ut.push(Ord::ny(rein, ms, ms + 80, p));
            } else {
                let o = ut.last_mut().unwrap();
                o.tekst.push_str(rein);
                o.slutt_ms = ms + 80;
                // Tegnsetting skal ikke trekke ned sikkerheten på ordet.
                if rein.chars().any(char::is_alphanumeric) {
                    o.p = o.p.min(p);
                }
            }
        }
        ut.retain(|o| !o.tekst.is_empty());
        if let Some(o) = ut.last_mut() {
            o.slutt_ms = o.slutt_ms.min(slutt as i64);
        }
    }
}

fn argmax(x: &[f32]) -> usize {
    x.iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |x| x.0)
}

fn sannsynlighet(x: &[f32], i: usize) -> f32 {
    let m = x.iter().copied().fold(f32::MIN, f32::max);
    let sum: f32 = x.iter().map(|v| (v - m).exp()).sum();
    (x[i] - m).exp() / sum
}

/// Biter på høyst `maks` sekunder, kuttet der det er stillest mot slutten av hver bit.
pub fn stille_kutt(lyd: &[f32], maks: f32, let_i: f32) -> Vec<(usize, usize)> {
    let grense = (maks * SR as f32) as usize;
    let ramme = SR / 20;
    let energi: Vec<f32> = lyd
        .chunks_exact(ramme)
        .map(|c| c.iter().map(|x| x * x).sum::<f32>() / ramme as f32)
        .collect();
    let glatt: Vec<f32> = (0..energi.len())
        .map(|i| {
            let v = &energi[i.saturating_sub(3)..(i + 3).min(energi.len())];
            v.iter().sum::<f32>() / v.len() as f32
        })
        .collect();
    let (mut ut, mut start) = (Vec::new(), 0);
    while lyd.len() - start > grense {
        let lo = (start + grense - (let_i * SR as f32) as usize) / ramme;
        let hi = ((start + grense) / ramme).min(glatt.len());
        let min = (lo..hi)
            .min_by(|&a, &b| glatt[a].total_cmp(&glatt[b]))
            .unwrap_or(lo);
        let kutt = min * ramme + ramme / 2;
        ut.push((start, kutt));
        start = kutt;
    }
    ut.push((start, lyd.len()));
    ut
}
