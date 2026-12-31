//! The user's word list inside the decoder: SentencePiece splitting and a boost tree (a port of
//! NeMo's GPU-PB by way of Klang's `phrase_boost.py`, Apache 2.0).

use std::collections::{HashMap, VecDeque};
use std::path::Path;

/// Just enough SentencePiece to split words into the same pieces the model uses.
pub struct Tokenizer {
    pieces: HashMap<String, (usize, f32)>,
    bpe: bool,
}

impl Tokenizer {
    pub fn read(p: &Path) -> std::io::Result<Self> {
        let d = std::fs::read(p)?;
        let mut pieces = HashMap::new();
        let mut bpe = false;
        let mut id = 0;
        for (field, v) in fields(&d) {
            match (field, v) {
                (1, Field::Bytes(b)) => {
                    let (mut s, mut bonus) = (String::new(), 0.0);
                    for (f, v) in fields(b) {
                        match (f, v) {
                            (1, Field::Bytes(x)) => s = String::from_utf8_lossy(x).into_owned(),
                            (2, Field::F32(x)) => bonus = x,
                            _ => {}
                        }
                    }
                    pieces.insert(s, (id, bonus));
                    id += 1;
                }
                // trainer_spec.model_type: 1 = unigram, 2 = bpe
                (2, Field::Bytes(b)) => {
                    bpe = fields(b)
                        .iter()
                        .any(|(f, v)| *f == 3 && matches!(v, Field::Int(2)));
                }
                _ => {}
            }
        }
        Ok(Self { pieces, bpe })
    }

    pub fn split(&self, s: &str) -> Vec<usize> {
        let s = format!("▁{}", s.trim().replace(' ', "▁"));
        let chars: Vec<String> = s.chars().map(String::from).collect();
        let pieces = if self.bpe {
            self.split_bpe(chars)
        } else {
            self.split_unigram(&chars)
        };
        pieces
            .iter()
            .map(|b| self.pieces.get(b).map_or(0, |x| x.0))
            .collect()
    }

    fn split_bpe(&self, mut b: Vec<String>) -> Vec<String> {
        loop {
            let best = (0..b.len().saturating_sub(1))
                .filter_map(|i| {
                    let pair = format!("{}{}", b[i], b[i + 1]);
                    self.pieces.get(&pair).map(|x| (i, x.1, pair))
                })
                .max_by(|x, y| x.1.total_cmp(&y.1).then(y.0.cmp(&x.0)));
            let Some((i, _, pair)) = best else { return b };
            b.splice(i..i + 2, [pair]);
        }
    }

    fn split_unigram(&self, t: &[String]) -> Vec<String> {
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
                let p = match self.pieces.get(&s) {
                    Some(x) => x.1,
                    None if j == i => -100.0,
                    None => continue,
                };
                if best[i].0 + p > best[j + 1].0 {
                    best[j + 1] = (best[i].0 + p, i);
                }
            }
        }
        let (mut out, mut j) = (Vec::new(), n);
        while j > 0 {
            let i = best[j].1;
            out.push(t[i..j].concat());
            j = i;
        }
        out.reverse();
        out
    }
}

enum Field<'a> {
    Int(u64),
    F32(f32),
    Bytes(&'a [u8]),
}

/// Minimal protobuf reader: only the fields we need; stops quietly at an unknown format.
fn fields(d: &[u8]) -> Vec<(u64, Field<'_>)> {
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
    let (mut i, mut out) = (0, Vec::new());
    while i < d.len() {
        let Some(k) = varint(d, &mut i) else { break };
        let v = match k & 7 {
            0 => varint(d, &mut i).map(Field::Int),
            1 => {
                i += 8;
                continue;
            }
            2 => varint(d, &mut i).and_then(|n| {
                let b = d.get(i..i + n as usize);
                i += n as usize;
                b.map(Field::Bytes)
            }),
            5 => {
                let b = d.get(i..i + 4);
                i += 4;
                b.map(|b| Field::F32(f32::from_le_bytes([b[0], b[1], b[2], b[3]])))
            }
            _ => None,
        };
        let Some(v) = v else { break };
        out.push((k >> 3, v));
    }
    out
}

struct Node {
    children: HashMap<usize, usize>,
    token: f32,
    sum: f32,
    ends: bool,
    fail: usize,
}

pub struct Boost {
    #[allow(clippy::type_complexity)]
    table: Vec<(HashMap<usize, f32>, HashMap<usize, usize>, f32)>,
}

impl Boost {
    pub fn new(terms: &[String], tok: &Tokenizer) -> Self {
        let root = || Node {
            children: HashMap::new(),
            token: 0.0,
            sum: 0.0,
            ends: false,
            fail: 0,
        };
        let mut n = vec![root()];
        for o in terms {
            let pieces = tok.split(o);
            let mut here = 0;
            for (i, &t) in pieces.iter().enumerate() {
                let last = i + 1 == pieces.len();
                let sum = n[here].sum;
                here = if let Some(&b) = n[here].children.get(&t) {
                    n[b].token = n[b].token.max(1.0);
                    n[b].sum = sum + n[b].token;
                    n[b].ends |= last;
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
                        ends: last,
                        ..root()
                    });
                    let b = n.len() - 1;
                    n[here].children.insert(t, b);
                    b
                };
            }
        }
        let mut queue: VecDeque<usize> = n[0].children.values().copied().collect();
        while let Some(x) = queue.pop_front() {
            for (t, b) in n[x].children.clone() {
                let mut f = n[x].fail;
                while f != 0 && !n[f].children.contains_key(&t) {
                    f = n[f].fail;
                }
                n[b].fail = n[f].children.get(&t).copied().unwrap_or(0);
                queue.push_back(b);
            }
        }
        let table = (0..n.len())
            .map(|s| {
                let (mut bonus, mut next) = (HashMap::new(), HashMap::new());
                let (mut here, mut back) = (s, 0.0);
                loop {
                    for (&t, &b) in &n[here].children {
                        next.entry(t).or_insert_with(|| {
                            bonus.insert(t, back + n[b].token);
                            b
                        });
                    }
                    if here == 0 {
                        break;
                    }
                    if !n[here].ends {
                        back += n[n[here].fail].sum - n[here].sum;
                    }
                    here = n[here].fail;
                }
                (bonus, next, back)
            })
            .collect();
        Self { table }
    }

    pub fn bonus(&self, s: usize) -> (&HashMap<usize, f32>, &HashMap<usize, usize>) {
        (&self.table[s].0, &self.table[s].1)
    }

    /// The bonus for every token that does not lead further into the word list.
    pub fn otherwise(&self, s: usize) -> f32 {
        self.table[s].2
    }
}
