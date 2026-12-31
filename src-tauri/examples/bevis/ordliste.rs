//! Ordlista inn i dekodingen: SentencePiece-oppdeling og et boosttre (port av NeMos
//! GPU-PB via Klangs `phrase_boost.py`, Apache 2.0).

use std::collections::{HashMap, VecDeque};
use std::path::Path;

/// Akkurat nok SentencePiece til å dele ord i de samme bitene som modellen bruker.
pub struct Tokenizer {
    biter: HashMap<String, (usize, f32)>,
    bpe: bool,
}

impl Tokenizer {
    pub fn les(p: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let d = std::fs::read(p)?;
        let mut biter = HashMap::new();
        let mut bpe = false;
        let mut id = 0;
        for (felt, v) in felter(&d) {
            match (felt, v) {
                (1, Verdi::Bytes(b)) => {
                    let (mut s, mut poeng) = (String::new(), 0.0);
                    for (f, v) in felter(b) {
                        match (f, v) {
                            (1, Verdi::Bytes(x)) => s = String::from_utf8_lossy(x).into_owned(),
                            (2, Verdi::F32(x)) => poeng = x,
                            _ => {}
                        }
                    }
                    biter.insert(s, (id, poeng));
                    id += 1;
                }
                // trainer_spec.model_type: 1 = unigram, 2 = bpe
                (2, Verdi::Bytes(b)) => {
                    bpe = felter(b)
                        .iter()
                        .any(|(f, v)| *f == 3 && matches!(v, Verdi::Tall(2)));
                }
                _ => {}
            }
        }
        Ok(Self { biter, bpe })
    }

    pub fn del(&self, s: &str) -> Vec<usize> {
        let s = format!("▁{}", s.trim().replace(' ', "▁"));
        let tegn: Vec<String> = s.chars().map(String::from).collect();
        let biter = if self.bpe {
            self.del_bpe(tegn)
        } else {
            self.del_unigram(&tegn)
        };
        biter
            .iter()
            .map(|b| self.biter.get(b).map_or(0, |x| x.0))
            .collect()
    }

    fn del_bpe(&self, mut b: Vec<String>) -> Vec<String> {
        loop {
            let beste = (0..b.len().saturating_sub(1))
                .filter_map(|i| {
                    let par = format!("{}{}", b[i], b[i + 1]);
                    self.biter.get(&par).map(|x| (i, x.1, par))
                })
                .max_by(|x, y| x.1.total_cmp(&y.1).then(y.0.cmp(&x.0)));
            let Some((i, _, par)) = beste else { return b };
            b.splice(i..i + 2, [par]);
        }
    }

    fn del_unigram(&self, t: &[String]) -> Vec<String> {
        let n = t.len();
        let mut best = vec![(f32::MIN, 0usize); n + 1];
        best[0] = (0.0, 0);
        for i in 0..n {
            if best[i].0 == f32::MIN {
                continue;
            }
            let mut s = String::new();
            for j in i..n.min(i + 24) {
                s.push_str(&t[j]);
                let p = match self.biter.get(&s) {
                    Some(x) => x.1,
                    None if j == i => -100.0,
                    None => continue,
                };
                if best[i].0 + p > best[j + 1].0 {
                    best[j + 1] = (best[i].0 + p, i);
                }
            }
        }
        let (mut ut, mut j) = (Vec::new(), n);
        while j > 0 {
            let i = best[j].1;
            ut.push(t[i..j].concat());
            j = i;
        }
        ut.reverse();
        ut
    }
}

enum Verdi<'a> {
    Tall(u64),
    F32(f32),
    Bytes(&'a [u8]),
}

/// Minimal protobuf-leser: bare feltene vi trenger, stopper stille ved ukjent format.
fn felter(d: &[u8]) -> Vec<(u64, Verdi<'_>)> {
    fn varint(d: &[u8], i: &mut usize) -> Option<u64> {
        let (mut v, mut s) = (0u64, 0);
        loop {
            let b = *d.get(*i)?;
            *i += 1;
            v |= u64::from(b & 127) << s;
            s += 7;
            if b < 128 || s > 63 {
                return Some(v);
            }
        }
    }
    let (mut i, mut ut) = (0, Vec::new());
    while i < d.len() {
        let Some(k) = varint(d, &mut i) else { break };
        let v = match k & 7 {
            0 => varint(d, &mut i).map(Verdi::Tall),
            1 => {
                i += 8;
                continue;
            }
            2 => varint(d, &mut i).and_then(|n| {
                let b = d.get(i..i + n as usize);
                i += n as usize;
                b.map(Verdi::Bytes)
            }),
            5 => {
                let b = d.get(i..i + 4);
                i += 4;
                b.map(|b| Verdi::F32(f32::from_le_bytes([b[0], b[1], b[2], b[3]])))
            }
            _ => None,
        };
        let Some(v) = v else { break };
        ut.push((k >> 3, v));
    }
    ut
}

struct Node {
    barn: HashMap<usize, usize>,
    token: f32,
    sum: f32,
    slutt: bool,
    fall: usize,
}

pub struct Boost {
    #[allow(clippy::type_complexity)]
    tabell: Vec<(HashMap<usize, f32>, HashMap<usize, usize>, f32)>,
}

impl Boost {
    pub fn ny(ord: &[String], tok: &Tokenizer) -> Self {
        let rot = || Node {
            barn: HashMap::new(),
            token: 0.0,
            sum: 0.0,
            slutt: false,
            fall: 0,
        };
        let mut n = vec![rot()];
        for o in ord {
            let biter = tok.del(o);
            let mut her = 0;
            for (i, &t) in biter.iter().enumerate() {
                let sist = i + 1 == biter.len();
                let sum = n[her].sum;
                her = if let Some(&b) = n[her].barn.get(&t) {
                    n[b].token = n[b].token.max(1.0);
                    n[b].sum = sum + n[b].token;
                    n[b].slutt |= sist;
                    b
                } else {
                    let p = if i > 0 {
                        2.0 + ((i + 1) as f32).ln()
                    } else {
                        1.0
                    };
                    n.push(Node {
                        token: p,
                        sum: sum + p,
                        slutt: sist,
                        ..rot()
                    });
                    let b = n.len() - 1;
                    n[her].barn.insert(t, b);
                    b
                };
            }
        }
        let mut ko: VecDeque<usize> = n[0].barn.values().copied().collect();
        while let Some(x) = ko.pop_front() {
            for (t, b) in n[x].barn.clone() {
                let mut f = n[x].fall;
                while f != 0 && !n[f].barn.contains_key(&t) {
                    f = n[f].fall;
                }
                n[b].fall = n[f].barn.get(&t).copied().unwrap_or(0);
                ko.push_back(b);
            }
        }
        let tabell = (0..n.len())
            .map(|s| {
                let (mut bonus, mut neste) = (HashMap::new(), HashMap::new());
                let (mut her, mut tilbake) = (s, 0.0);
                loop {
                    for (&t, &b) in &n[her].barn {
                        neste.entry(t).or_insert_with(|| {
                            bonus.insert(t, tilbake + n[b].token);
                            b
                        });
                    }
                    if her == 0 {
                        break;
                    }
                    if !n[her].slutt {
                        tilbake += n[n[her].fall].sum - n[her].sum;
                    }
                    her = n[her].fall;
                }
                (bonus, neste, tilbake)
            })
            .collect();
        Self { tabell }
    }

    pub fn poeng(&self, s: usize) -> (&HashMap<usize, f32>, &HashMap<usize, usize>) {
        (&self.tabell[s].0, &self.tabell[s].1)
    }

    /// Poenget for alle tokens som ikke fører videre i ordlista.
    pub fn ellers(&self, s: usize) -> f32 {
        self.tabell[s].2
    }
}
