//! Words, normalisation and word-by-word comparison.
//!
//! Pure functions. Two transcripts are compared on what was SAID, so punctuation, casing,
//! fillers, stutters and the spelling of numbers («14 000» / «fjorten tusen») never count as a
//! difference. `Lang` is passed explicitly: «to» is a number in Norwegian and a preposition in
//! English.

/// The language rules a comparison runs under. Everything that isn't English is treated as
/// Norwegian — the two languages the app supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    No,
    En,
}

impl Lang {
    pub fn from_code(code: &str) -> Self {
        if code.to_lowercase().starts_with("en") {
            Lang::En
        } else {
            Lang::No
        }
    }
}

/// A word ready for comparison, with the source-word range it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Tok {
    pub s: String,
    pub from: usize,
    pub to: usize,
}

fn clean(s: &str) -> String {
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

fn english_number(s: &str) -> Option<(u64, bool)> {
    const SMALL: [&str; 20] = [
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
    const TENS: [&str; 8] = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    if let Some(i) = SMALL.iter().position(|x| *x == s) {
        return Some((i as u64, false));
    }
    if let Some(i) = TENS.iter().position(|x| *x == s) {
        return Some((i as u64 * 10 + 20, false));
    }
    match s {
        "hundred" => Some((100, true)),
        "thousand" => Some((1000, true)),
        _ => None,
    }
}

fn number_word(s: &str, lang: Lang) -> Option<(u64, bool)> {
    if lang == Lang::En {
        return english_number(s);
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
            for ten in [
                "tjue", "tretti", "førti", "femti", "seksti", "sytti", "åtti", "nitti",
            ] {
                if let Some(r) = s.strip_prefix(ten)
                    && let Some((e, false)) = number_word(r, lang)
                    && (1..10).contains(&e)
                {
                    return Some((number_word(ten, lang)?.0 + e, false));
                }
            }
            for (name, g) in [("tusen", 1000), ("hundre", 100)] {
                if let Some(r) = s.strip_suffix(name)
                    && let Some((e, false)) = number_word(r, lang)
                {
                    return Some((e * g, false));
                }
            }
            return None;
        }
    };
    Some((v, false))
}

const SMALL: [&str; 13] = [
    "null", "en", "to", "tre", "fire", "fem", "seks", "sju", "åtte", "ni", "ti", "elleve", "tolv",
];

/// Norwegian prose spells out numbers up to twelve. English keeps digits here: writing «2» as
/// the Norwegian «to» would make it equal to the English preposition.
fn small_number(v: u64, lang: Lang) -> Option<String> {
    match lang {
        Lang::No => SMALL.get(v as usize).map(|x| x.to_string()),
        Lang::En => None,
    }
}

fn has_digit(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_digit())
}

fn filler(s: &str, lang: Lang) -> bool {
    match s {
        "uh" | "um" | "uhm" | "hmm" | "hm" | "mm" | "mhm" | "eh" | "øh" | "ehm" | "ah" => true,
        "er" => lang == Lang::En,
        _ => false,
    }
}

/// English contractions are written out: «we've» and «we have» are the same thing said.
fn write_out(part: &str, lang: Lang) -> Vec<String> {
    if lang != Lang::En {
        return vec![clean(part)];
    }
    let l = part.to_lowercase().replace('’', "'");
    let l = l.trim_matches(|c: char| !c.is_alphanumeric() && c != '%');
    let whole = match l {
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
    if !whole.is_empty() {
        return whole.split(' ').map(String::from).collect();
    }
    for (short, long) in [
        ("n't", "not"),
        ("'ve", "have"),
        ("'re", "are"),
        ("'ll", "will"),
        ("'m", "am"),
        ("'d", "would"),
        ("%", "percent"),
    ] {
        if let Some(r) = l.strip_suffix(short) {
            return vec![clean(r), long.into()];
        }
    }
    match l.strip_suffix("'s") {
        Some(
            r
            @ ("it" | "that" | "there" | "what" | "he" | "she" | "here" | "who" | "where" | "how"),
        ) => vec![r.into(), "is".into()],
        _ => vec![clean(l)],
    }
}

/// Lower case, no punctuation, and numbers written one way, so «14 000» and «fjorten tusen»
/// count as equal.
pub fn tokens<'a>(words: impl Iterator<Item = &'a str>, lang: Lang) -> Vec<Tok> {
    let mut raw: Vec<Tok> = Vec::new();
    for (i, o) in words.enumerate() {
        for part in o.split(['-', '–', '—', '/', ' ']) {
            for s in write_out(part, lang) {
                if s.is_empty() || filler(&s, lang) {
                    continue;
                }
                // «of of of»: stutters and repeats are not a difference in content.
                match raw.last_mut().filter(|t| t.s == s && !has_digit(&s)) {
                    Some(t) => t.to = i + 1,
                    None => raw.push(Tok {
                        s,
                        from: i,
                        to: i + 1,
                    }),
                }
            }
        }
    }
    let mut out: Vec<Tok> = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        // Digit groups: «14 000»
        if raw[i].s.chars().all(|c| c.is_ascii_digit()) {
            let mut s = raw[i].s.clone();
            let mut j = i + 1;
            while j < raw.len()
                && s.len() < 7
                && raw[j].s.len() == 3
                && raw[j].s.chars().all(|c| c.is_ascii_digit())
            {
                s.push_str(&raw[j].s);
                j += 1;
            }
            let v: u64 = s.parse().unwrap_or(u64::MAX);
            out.push(Tok {
                s: small_number(v, lang).unwrap_or(s),
                from: raw[i].from,
                to: raw[j - 1].to,
            });
            i = j;
            continue;
        }
        // Number words: «fjorten tusen fem hundre og tjue»
        if number_word(&raw[i].s, lang).is_some() {
            let (mut sum, mut part, mut j, mut last) = (0u64, 0u64, i, i);
            while j < raw.len() {
                if matches!(raw[j].s.as_str(), "og" | "and")
                    && j > i
                    && j + 1 < raw.len()
                    && (part >= 100 || sum > 0)
                {
                    if number_word(&raw[j + 1].s, lang).is_none_or(|x| x.1) {
                        break;
                    }
                    j += 1;
                    continue;
                }
                match number_word(&raw[j].s, lang) {
                    Some((1000, true)) => {
                        sum += part.max(1) * 1000;
                        part = 0;
                    }
                    Some((100, true)) => part = part.max(1) * 100,
                    Some((v, _))
                        if part == 0
                            || (part % 100 == 0 && v < 100)
                            || (part % 100 >= 20 && part % 10 == 0 && (1..10).contains(&v)) =>
                    {
                        if v >= 1000 {
                            sum += v;
                        } else {
                            part += v;
                        }
                    }
                    _ => break,
                }
                last = j;
                j += 1;
            }
            let v = sum + part;
            if v > 12 || lang == Lang::En {
                out.push(Tok {
                    s: small_number(v, lang).unwrap_or_else(|| v.to_string()),
                    from: raw[i].from,
                    to: raw[last].to,
                });
                i = last + 1;
                continue;
            }
        }
        let mut t = raw[i].clone();
        if t.s == "syv" {
            t.s = "sju".into();
        }
        out.push(t);
        i += 1;
    }
    out
}

pub fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diag = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let next = (diag + usize::from(ca != *cb))
                .min(row[j] + 1)
                .min(row[j + 1] + 1);
            diag = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// 0 = different, 1 = identical.
pub fn similarity(a: &str, b: &str) -> f32 {
    let n = a.chars().count().max(b.chars().count());
    if n == 0 {
        return 1.0;
    }
    1.0 - distance(a, b) as f32 / n as f32
}

/// A place where two texts differ: tokens [a0,a1) against [b0,b1). One of them may be empty.
#[derive(Debug, Clone, PartialEq)]
pub struct Diff {
    pub a: (usize, usize),
    pub b: (usize, usize),
}

pub struct Comparison {
    pub diffs: Vec<Diff>,
    pub swapped: usize,
    pub missing: usize,
    pub extra: usize,
}

/// How far from the diagonal two transcripts may drift. The listeners hear the same audio, so
/// they never get far apart; the band keeps an hour-long recording at tens of megabytes
/// instead of the square of its word count.
const BAND: usize = 600;

/// Line up two texts word by word. `a` is the text being judged, `b` is the other one.
pub fn compare(a: &[Tok], b: &[Tok]) -> Comparison {
    let (n, m) = (a.len(), b.len());
    // Cost in thousandths. A swapped word costs 1, but slightly less when the words look
    // alike, so «karisma/kerygma» pair up instead of pairing with a random neighbour.
    let half = BAND + n.abs_diff(m);
    let width = (2 * half + 1).min(m + 1);
    let first = |i: usize| {
        let centre = (i * m).checked_div(n).unwrap_or(0);
        centre.saturating_sub(half).min(m + 1 - width)
    };
    const FAR: u32 = u32::MAX / 2;
    let mut cost = vec![FAR; (n + 1) * width];
    let at = |cost: &[u32], i: usize, j: usize| {
        let f = first(i);
        if j < f || j >= f + width {
            FAR
        } else {
            cost[i * width + j - f]
        }
    };
    let swap = |x: &str, y: &str| {
        if x == y {
            0
        } else {
            1000 - (similarity(x, y) * 9.0) as u32
        }
    };
    for i in 0..=n {
        let f = first(i);
        for j in f..f + width {
            let mut c = if i == 0 && j == 0 { 0 } else { FAR };
            if i > 0 && j > 0 {
                c = c.min(at(&cost, i - 1, j - 1) + swap(&a[i - 1].s, &b[j - 1].s));
            }
            if i > 0 {
                c = c.min(at(&cost, i - 1, j) + 1000);
            }
            if j > 0 {
                c = c.min(at(&cost, i, j - 1) + 1000);
            }
            cost[i * width + j - f] = c;
        }
    }
    let (mut i, mut j) = (n, m);
    let mut steps: Vec<(bool, usize, usize)> = Vec::new(); // (equal, i, j) after the step, backwards
    let (mut swapped, mut missing, mut extra) = (0, 0, 0);
    while i > 0 || j > 0 {
        let here = at(&cost, i, j);
        if i > 0 && j > 0 {
            let c = swap(&a[i - 1].s, &b[j - 1].s);
            if here == at(&cost, i - 1, j - 1) + c {
                i -= 1;
                j -= 1;
                swapped += usize::from(c > 0);
                steps.push((c == 0, i, j));
                continue;
            }
        }
        if i > 0 && here == at(&cost, i - 1, j) + 1000 {
            i -= 1;
            extra += 1;
        } else {
            j -= 1;
            missing += 1;
        }
        steps.push((false, i, j));
    }
    steps.reverse();
    let mut diffs: Vec<Diff> = Vec::new();
    let mut open = false;
    for (x, &(same, i, j)) in steps.iter().enumerate() {
        let (ni, nj) = steps.get(x + 1).map_or((n, m), |p| (p.1, p.2));
        if same {
            open = false;
        } else if open {
            let u = diffs.last_mut().unwrap();
            u.a.1 = ni;
            u.b.1 = nj;
        } else {
            diffs.push(Diff {
                a: (i, ni),
                b: (j, nj),
            });
            open = true;
        }
    }
    Comparison {
        diffs,
        swapped,
        missing,
        extra,
    }
}

impl Comparison {
    pub fn errors(&self) -> usize {
        self.swapped + self.missing + self.extra
    }
}

/// A rough Norwegian phonetic key: equal keys mean the words can sound the same.
pub fn sound_key(s: &str) -> String {
    // One word at a time: «Bjarte Ibstebø» has no «ei» sound across the word gap.
    let mut out = String::new();
    for c in s
        .split_whitespace()
        .flat_map(|o| word_sound(o).chars().collect::<Vec<_>>())
    {
        if !out.ends_with(c) {
            out.push(c);
        }
    }
    out
}

fn word_sound(s: &str) -> String {
    let mut s = clean(s);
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
        tokens(s.split(' '), Lang::No)
            .into_iter()
            .map(|t| t.s)
            .collect()
    }
    #[test]
    fn numbers_compare_equal() {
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
    fn english_numbers_and_norwegian_words_stay_apart() {
        assert_eq!(t("to eleven"), ["to", "eleven"]);
        let en = |s: &str| -> Vec<String> {
            tokens(s.split(' '), Lang::En)
                .into_iter()
                .map(|t| t.s)
                .collect()
        };
        assert_eq!(en("twenty five years"), en("25 years"));
        assert_ne!(en("go 2 school"), en("go to school"));
        assert_eq!(en("we've seen it's fine"), en("we have seen it is fine"));
    }
    #[test]
    fn long_recordings_line_up_inside_the_band() {
        let long: Vec<String> = (0..1500).map(|i| format!("w{}", i * 7919 % 1511)).collect();
        let a = tokens(long.iter().map(String::as_str), Lang::No);
        let mut b = a.clone();
        b.drain(700..780); // the other listener skipped 80 words
        let c = compare(&a, &b);
        assert_eq!(c.errors(), 80);
        assert_eq!(
            c.diffs,
            [Diff {
                a: (700, 780),
                b: (700, 700)
            }]
        );
    }
    #[test]
    fn one_differing_place_is_one_range() {
        let a = tokens(
            "vi leser fra romer brevet kapittel åtte".split(' '),
            Lang::No,
        );
        let b = tokens("vi leser fra Romerbrevet kapittel 8".split(' '), Lang::No);
        let s = compare(&a, &b);
        assert_eq!(s.diffs.len(), 1);
        assert_eq!(s.diffs[0].a, (3, 5));
        assert_eq!(s.diffs[0].b, (3, 4));
        assert_eq!(s.errors(), 2);
    }
    #[test]
    fn a_missing_word_is_an_empty_range() {
        let a = tokens("jeg er her".split(' '), Lang::No);
        let b = tokens("jeg er ikke her".split(' '), Lang::No);
        let s = compare(&a, &b);
        assert_eq!(
            s.diffs,
            [Diff {
                a: (2, 2),
                b: (2, 3)
            }]
        );
        assert_eq!(s.missing, 1);
        assert!(compare(&a, &a).diffs.is_empty());
    }
    #[test]
    fn names_that_sound_alike() {
        assert_eq!(sound_key("Thore"), sound_key("Tore"));
        assert_eq!(sound_key("romer brevet"), sound_key("Romerbrevet"));
        assert!(similarity(&sound_key("Bjarte Ibstebø"), &sound_key("Bjarte Ydstebø")) > 0.85);
        assert!(similarity(&sound_key("kerigma"), &sound_key("kerygma")) > 0.99);
        assert!(similarity(&sound_key("Solheim"), &sound_key("Bakke")) < 0.5);
    }
}
