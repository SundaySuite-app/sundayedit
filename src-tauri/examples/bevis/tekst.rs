//! Ord, normalisering og ord-mot-ord-sammenligning.

use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ord {
    pub tekst: String,
    pub start_ms: i64,
    pub slutt_ms: i64,
    /// 0..1
    pub p: f32,
}

impl Ord {
    pub fn ny(t: &str, a: i64, b: i64, p: f32) -> Self {
        Self {
            tekst: t.to_string(),
            start_ms: a,
            slutt_ms: b,
            p,
        }
    }
}

/// Et ord klart for sammenligning, med hvilke kildeord det kom fra.
#[derive(Debug, Clone, PartialEq)]
pub struct Tok {
    pub s: String,
    pub fra: usize,
    pub til: usize,
}

fn rens(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' => 'e',
            'ò' | 'ó' | 'ô' => 'o',
            c => c,
        })
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Språket i opptaket. «to» og «eleven» er tall på det ene språket og vanlige ord på det andre.
static ENGELSK: AtomicBool = AtomicBool::new(false);

pub fn sett_engelsk(ja: bool) {
    ENGELSK.store(ja, Ordering::Relaxed);
}

fn engelsk_tallord(s: &str) -> Option<(u64, bool)> {
    const SMAA: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TIERE: [&str; 8] = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    if let Some(i) = SMAA.iter().position(|x| *x == s) {
        return Some((i as u64, false));
    }
    if let Some(i) = TIERE.iter().position(|x| *x == s) {
        return Some((i as u64 * 10 + 20, false));
    }
    match s {
        "hundred" => Some((100, true)),
        "thousand" => Some((1000, true)),
        _ => None,
    }
}

fn tallord(s: &str) -> Option<(u64, bool)> {
    if ENGELSK.load(Ordering::Relaxed) {
        return engelsk_tallord(s);
    }
    let v = match s {
        "null" => 0,
        "en" | "ett" | "én" => 1,
        "to" => 2,
        "tre" => 3,
        "fire" => 4,
        "fem" => 5,
        "seks" => 6,
        "sju" | "syv" => 7,
        "åtte" => 8,
        "ni" => 9,
        "ti" => 10,
        "elleve" => 11,
        "tolv" => 12,
        "tretten" => 13,
        "fjorten" => 14,
        "femten" => 15,
        "seksten" => 16,
        "sytten" => 17,
        "atten" => 18,
        "nitten" => 19,
        "tjue" | "tyve" => 20,
        "tretti" | "tredve" => 30,
        "førti" => 40,
        "femti" => 50,
        "seksti" => 60,
        "sytti" => 70,
        "åtti" => 80,
        "nitti" => 90,
        "hundre" => return Some((100, true)),
        "tusen" => return Some((1000, true)),
        _ => {
            // «tjuefem», «nittenhundre», «totusen»
            for ti in [
                "tjue", "tretti", "førti", "femti", "seksti", "sytti", "åtti", "nitti",
            ] {
                if let Some(r) = s.strip_prefix(ti)
                    && let Some((e, false)) = tallord(r)
                    && (1..10).contains(&e)
                {
                    return Some((tallord(ti)?.0 + e, false));
                }
            }
            for (navn, g) in [("tusen", 1000), ("hundre", 100)] {
                if let Some(r) = s.strip_suffix(navn)
                    && let Some((e, false)) = tallord(r)
                {
                    return Some((e * g, false));
                }
            }
            return None;
        }
    };
    Some((v, false))
}

const SMAA: [&str; 13] = [
    "null", "en", "to", "tre", "fire", "fem", "seks", "sju", "åtte", "ni", "ti", "elleve", "tolv",
];

fn har_siffer(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_digit())
}

fn engelsk() -> bool {
    ENGELSK.load(Ordering::Relaxed)
}

fn fyllord(s: &str) -> bool {
    match s {
        "uh" | "um" | "uhm" | "hmm" | "hm" | "mm" | "mhm" | "eh" | "øh" | "ehm" | "ah" => true,
        "er" => engelsk(),
        _ => false,
    }
}

/// Engelske sammentrekninger skrives helt ut: «we've» og «we have» er det samme.
fn skriv_ut(del: &str) -> Vec<String> {
    if !engelsk() {
        return vec![rens(del)];
    }
    let l = del.to_lowercase().replace('’', "'");
    let l = l.trim_matches(|c: char| !c.is_alphanumeric() && c != '%');
    let hele = match l {
        "can't" | "cannot" => "can not",
        "won't" => "will not",
        "gonna" => "going to",
        "wanna" => "want to",
        "kinda" => "kind of",
        "alright" => "all right",
        "ok" => "okay",
        "yes" | "yep" => "yeah",
        "let's" => "let us",
        "3rd" => "third",
        "2nd" => "second",
        "1st" => "first",
        _ => "",
    };
    if !hele.is_empty() {
        return hele.split(' ').map(String::from).collect();
    }
    for (kort, langt) in [
        ("n't", "not"),
        ("'ve", "have"),
        ("'re", "are"),
        ("'ll", "will"),
        ("'m", "am"),
        ("'d", "would"),
        ("%", "percent"),
    ] {
        if let Some(r) = l.strip_suffix(kort) {
            return vec![rens(r), langt.into()];
        }
    }
    match l.strip_suffix("'s") {
        Some(
            r
            @ ("it" | "that" | "there" | "what" | "he" | "she" | "here" | "who" | "where" | "how"),
        ) => vec![r.into(), "is".into()],
        _ => vec![rens(l)],
    }
}

/// Små bokstaver, uten tegnsetting, og med tall skrevet på samme måte, slik at «14 000» og
/// «fjorten tusen» teller som likt.
pub fn tokens<'a>(ord: impl Iterator<Item = &'a str>) -> Vec<Tok> {
    let mut inn: Vec<Tok> = Vec::new();
    for (i, o) in ord.enumerate() {
        for del in o.split(['-', '–', '—', '/', ' ']) {
            for s in skriv_ut(del) {
                if s.is_empty() || fyllord(&s) {
                    continue;
                }
                // «of of of»: stamming og gjentakelser er ikke forskjell i innhold.
                match inn.last_mut().filter(|t| t.s == s && !har_siffer(&s)) {
                    Some(t) => t.til = i + 1,
                    None => inn.push(Tok {
                        s,
                        fra: i,
                        til: i + 1,
                    }),
                }
            }
        }
    }
    let mut ut: Vec<Tok> = Vec::new();
    let mut i = 0;
    while i < inn.len() {
        // Tallgrupper: «14 000»
        if inn[i].s.chars().all(|c| c.is_ascii_digit()) {
            let mut s = inn[i].s.clone();
            let mut j = i + 1;
            while j < inn.len()
                && s.len() < 7
                && inn[j].s.len() == 3
                && inn[j].s.chars().all(|c| c.is_ascii_digit())
            {
                s.push_str(&inn[j].s);
                j += 1;
            }
            let v: u64 = s.parse().unwrap_or(u64::MAX);
            ut.push(Tok {
                s: SMAA.get(v as usize).map_or(s, |x| x.to_string()),
                fra: inn[i].fra,
                til: inn[j - 1].til,
            });
            i = j;
            continue;
        }
        // Tallord: «fjorten tusen fem hundre og tjue»
        if tallord(&inn[i].s).is_some() {
            let (mut sum, mut del, mut j, mut sist) = (0u64, 0u64, i, i);
            while j < inn.len() {
                if matches!(inn[j].s.as_str(), "og" | "and")
                    && j > i
                    && j + 1 < inn.len()
                    && (del >= 100 || sum > 0)
                {
                    if tallord(&inn[j + 1].s).is_none_or(|x| x.1) {
                        break;
                    }
                    j += 1;
                    continue;
                }
                match tallord(&inn[j].s) {
                    Some((1000, true)) => {
                        sum += del.max(1) * 1000;
                        del = 0;
                    }
                    Some((100, true)) => del = del.max(1) * 100,
                    Some((v, _))
                        if del == 0
                            || (del % 100 == 0 && v < 100)
                            || (del % 100 >= 20 && del % 10 == 0 && (1..10).contains(&v)) =>
                    {
                        if v >= 1000 {
                            sum += v;
                        } else {
                            del += v;
                        }
                    }
                    _ => break,
                }
                sist = j;
                j += 1;
            }
            let v = sum + del;
            if v > 12 || ENGELSK.load(Ordering::Relaxed) {
                ut.push(Tok {
                    s: SMAA
                        .get(v as usize)
                        .map_or(v.to_string(), |x| x.to_string()),
                    fra: inn[i].fra,
                    til: inn[sist].til,
                });
                i = sist + 1;
                continue;
            }
        }
        let mut t = inn[i].clone();
        if t.s == "syv" {
            t.s = "sju".into();
        }
        ut.push(t);
        i += 1;
    }
    ut
}

pub fn avstand(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut rad: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diag = rad[0];
        rad[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let ny = (diag + usize::from(ca != *cb))
                .min(rad[j] + 1)
                .min(rad[j + 1] + 1);
            diag = rad[j + 1];
            rad[j + 1] = ny;
        }
    }
    rad[b.len()]
}

/// 0 = ulikt, 1 = likt.
pub fn likhet(a: &str, b: &str) -> f32 {
    let n = a.chars().count().max(b.chars().count());
    if n == 0 {
        return 1.0;
    }
    1.0 - avstand(a, b) as f32 / n as f32
}

/// Et sted der to tekster er ulike: tokens [a0,a1) mot [b0,b1). Den ene kan være tom.
#[derive(Debug, Clone, PartialEq)]
pub struct Ulik {
    pub a: (usize, usize),
    pub b: (usize, usize),
}

pub struct Sammenligning {
    pub ulike: Vec<Ulik>,
    pub byttet: usize,
    pub mangler: usize,
    pub ekstra: usize,
}

/// Stiller opp to tekster ord mot ord. `a` er teksten som vurderes, `b` er den andre.
pub fn sammenlign(a: &[Tok], b: &[Tok]) -> Sammenligning {
    let (n, m) = (a.len(), b.len());
    // Kostnad i tusendeler. Byttet ord koster 1, men litt mindre når ordene ligner, slik at
    // «karisma/kerygma» stilles mot hverandre i stedet for mot et tilfeldig naboord.
    let mut k = vec![0u32; (n + 1) * (m + 1)];
    let ix = |i: usize, j: usize| i * (m + 1) + j;
    for i in 1..=n {
        k[ix(i, 0)] = i as u32 * 1000;
    }
    for j in 1..=m {
        k[ix(0, j)] = j as u32 * 1000;
    }
    let bytt = |x: &str, y: &str| {
        if x == y {
            0
        } else {
            1000 - (likhet(x, y) * 9.0) as u32
        }
    };
    for i in 1..=n {
        for j in 1..=m {
            k[ix(i, j)] = (k[ix(i - 1, j - 1)] + bytt(&a[i - 1].s, &b[j - 1].s))
                .min(k[ix(i - 1, j)] + 1000)
                .min(k[ix(i, j - 1)] + 1000);
        }
    }
    let (mut i, mut j) = (n, m);
    let mut par: Vec<(bool, usize, usize)> = Vec::new(); // (likt, i, j) etter steget, baklengs
    let (mut byttet, mut mangler, mut ekstra) = (0, 0, 0);
    while i > 0 || j > 0 {
        let her = k[ix(i, j)];
        if i > 0 && j > 0 {
            let c = bytt(&a[i - 1].s, &b[j - 1].s);
            if her == k[ix(i - 1, j - 1)] + c {
                i -= 1;
                j -= 1;
                byttet += usize::from(c > 0);
                par.push((c == 0, i, j));
                continue;
            }
        }
        if i > 0 && her == k[ix(i - 1, j)] + 1000 {
            i -= 1;
            ekstra += 1;
        } else {
            j -= 1;
            mangler += 1;
        }
        par.push((false, i, j));
    }
    par.reverse();
    let mut ulike: Vec<Ulik> = Vec::new();
    let mut aapen = false;
    for (x, &(lik, i, j)) in par.iter().enumerate() {
        let (ni, nj) = par.get(x + 1).map_or((n, m), |p| (p.1, p.2));
        if lik {
            aapen = false;
        } else if aapen {
            let u = ulike.last_mut().unwrap();
            u.a.1 = ni;
            u.b.1 = nj;
        } else {
            ulike.push(Ulik {
                a: (i, ni),
                b: (j, nj),
            });
            aapen = true;
        }
    }
    Sammenligning {
        ulike,
        byttet,
        mangler,
        ekstra,
    }
}

impl Sammenligning {
    pub fn feil(&self) -> usize {
        self.byttet + self.mangler + self.ekstra
    }
}

/// Grov norsk lydnøkkel: like nøkler betyr at ordene kan høres like ut.
pub fn lyd(s: &str) -> String {
    // Ett ord om gangen: «Bjarte Ibstebø» har ingen «ei»-lyd.
    let mut ut = String::new();
    for c in s
        .split_whitespace()
        .flat_map(|o| lyd_ord(o).chars().collect::<Vec<_>>())
    {
        if !ut.ends_with(c) {
            ut.push(c);
        }
    }
    ut
}

fn lyd_ord(s: &str) -> String {
    let mut s = rens(s);
    for (a, b) in [
        ("skj", "S"),
        ("sj", "S"),
        ("kj", "S"),
        ("tj", "S"),
        ("ch", "k"),
        ("ck", "k"),
        ("ph", "f"),
        ("th", "t"),
        ("hv", "v"),
        ("hj", "j"),
        ("gj", "j"),
        ("aa", "o"),
        ("ei", "E"),
        ("eg", "E"),
        ("nd", "n"),
        ("ld", "l"),
        ("rd", "r"),
        ("w", "v"),
        ("z", "s"),
        ("c", "k"),
        ("q", "k"),
        ("x", "ks"),
        ("å", "o"),
        ("æ", "e"),
        ("y", "i"),
        ("d", "t"),
        ("b", "p"),
        ("g", "k"),
    ] {
        s = s.replace(a, b);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t(s: &str) -> Vec<String> {
        tokens(s.split(' ')).into_iter().map(|t| t.s).collect()
    }
    #[test]
    fn tall_blir_like() {
        assert_eq!(t("14 000 kroner"), t("fjorten tusen kroner"));
        assert_eq!(t("kapittel 8"), t("kapittel åtte"));
        assert_eq!(t("1 250"), t("ett tusen to hundre og femti"));
        assert_eq!(t("i 1985"), ["i", "1985"]);
        assert_eq!(t("nittenhundre og åttifem"), ["1985"]);
        assert_eq!(
            t("en mann og to kvinner"),
            ["en", "mann", "og", "to", "kvinner"]
        );
        assert_eq!(t("tre og fire"), ["tre", "og", "fire"]);
    }
    #[test]
    fn engelske_tall() {
        // Kjører begge språk i samme test, siden språket er felles for hele programmet.
        assert_eq!(t("to eleven"), ["to", "eleven"]);
        assert_eq!(engelsk_tallord("eleven"), Some((11, false)));
        assert_eq!(engelsk_tallord("to"), None);
    }
    #[test]
    fn ulikt_sted_blir_ett_omraade() {
        let a = tokens("vi leser fra romer brevet kapittel åtte".split(' '));
        let b = tokens("vi leser fra Romerbrevet kapittel 8".split(' '));
        let s = sammenlign(&a, &b);
        assert_eq!(s.ulike.len(), 1);
        assert_eq!(s.ulike[0].a, (3, 5));
        assert_eq!(s.ulike[0].b, (3, 4));
        assert_eq!(s.feil(), 2);
    }
    #[test]
    fn manglende_ord_gir_tomt_omraade() {
        let a = tokens("jeg er her".split(' '));
        let b = tokens("jeg er ikke her".split(' '));
        let s = sammenlign(&a, &b);
        assert_eq!(
            s.ulike,
            [Ulik {
                a: (2, 2),
                b: (2, 3)
            }]
        );
        assert_eq!(s.mangler, 1);
        assert!(sammenlign(&a, &a).ulike.is_empty());
    }
    #[test]
    fn lydlike_navn() {
        assert_eq!(lyd("Thore"), lyd("Tore"));
        assert_eq!(lyd("romer brevet"), lyd("Romerbrevet"));
        assert!(likhet(&lyd("Bjarte Ibstebø"), &lyd("Bjarte Ydstebø")) > 0.85);
        assert!(likhet(&lyd("kerigma"), &lyd("kerygma")) > 0.99);
        assert!(likhet(&lyd("Solheim"), &lyd("Bakke")) < 0.5);
    }
}
