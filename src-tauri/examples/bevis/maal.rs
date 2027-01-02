//! Måler spørsmålene mot en fasit.

use serde::Serialize;

use sundayedit_lib::services::doubt::{
    HeardWord, join,
    signals::{Doubt, DoubtGroup, DoubtSignal},
    text::{Lang, Tok, compare, tokens},
};

#[derive(Debug, Serialize, Clone)]
pub struct Feilsted {
    pub fra: usize,
    pub til: usize,
    pub fasit: String,
    pub ordfeil: usize,
}

pub fn feilsteder(ord: &[HeardWord], fasit: &str, sprak: Lang) -> (Vec<Feilsted>, usize, usize) {
    let a = tokens(ord.iter().map(|o| o.text.as_str()), sprak);
    let b = tokens(fasit.split_whitespace(), sprak);
    let s = compare(&a, &b);
    let steder = s
        .diffs
        .iter()
        .map(|u| {
            let (fra, til) = if u.a.0 == u.a.1 {
                let i = a.get(u.a.0).map_or(ord.len(), |t| t.from);
                (i, i)
            } else {
                (a[u.a.0].from, a[u.a.1 - 1].to)
            };
            Feilsted {
                fra,
                til,
                fasit: b[u.b.0..u.b.1]
                    .iter()
                    .map(|t: &Tok| t.s.as_str())
                    .collect::<Vec<_>>()
                    .join(" "),
                ordfeil: (u.a.1 - u.a.0).max(u.b.1 - u.b.0),
            }
        })
        .collect();
    (steder, s.errors(), b.len())
}

/// Treffer markeringen feilen? Et sted uten lengde må ligge inntil eller inne i det andre.
pub fn treffer(t: &Doubt, f: &Feilsted) -> bool {
    if t.from == t.to || f.fra == f.til {
        t.from <= f.til && f.fra <= t.to
    } else {
        t.from < f.til && f.fra < t.to
    }
}

fn norm(s: &str, sprak: Lang) -> Vec<String> {
    tokens(s.split_whitespace(), sprak)
        .into_iter()
        .map(|t| t.s)
        .collect()
}

/// Området som dekker både tvilen og feilene den treffer, og hva fasiten sier der.
fn omraade(
    ord: &[HeardWord],
    t: &Doubt,
    her: &[&Feilsted],
    sprak: Lang,
) -> (usize, usize, Vec<String>) {
    let a = her
        .iter()
        .map(|f| f.fra)
        .chain([t.from])
        .min()
        .unwrap_or(t.from);
    let b = her
        .iter()
        .map(|f| f.til)
        .chain([t.to])
        .max()
        .unwrap_or(t.to);
    let mut maalet = Vec::new();
    let mut i = a;
    while i <= b {
        if let Some(f) = her.iter().find(|f| f.fra == i) {
            maalet.extend(norm(&f.fasit, sprak));
            if f.til > f.fra {
                i = f.til;
                continue;
            }
        }
        if i < b {
            maalet.extend(norm(&ord[i].text, sprak));
        }
        i += 1;
    }
    (a, b, maalet)
}

fn med_forslag(
    ord: &[HeardWord],
    t: &Doubt,
    (a, b): (usize, usize),
    alt: &str,
    sprak: Lang,
) -> Vec<String> {
    let mut ny: Vec<String> = Vec::new();
    ord[a..t.from]
        .iter()
        .for_each(|o| ny.extend(norm(&o.text, sprak)));
    ny.extend(norm(alt, sprak));
    ord[t.to..b]
        .iter()
        .for_each(|o| ny.extend(norm(&o.text, sprak)));
    ny
}

/// Ett sted som må avgjøres: hva hver kilde sier der.
#[derive(Debug, Serialize)]
pub struct Sak {
    pub sporsmal: Option<usize>,
    /// Tid og tekst for spørsmålets første sted, så det kan kjennes igjen på tvers av kjøringer.
    pub merke: Option<(i64, String)>,
    pub poeng: f32,
    pub fra: usize,
    pub til: usize,
    pub start_ms: i64,
    pub slutt_ms: i64,
    pub for_: String,
    pub etter: String,
    pub hoved: String,
    pub fasit: String,
    pub andre: Vec<String>,
    pub p: f32,
    pub signaler: Vec<DoubtSignal>,
}

pub fn saker(ord: &[HeardWord], fasit: &str, sp: &[DoubtGroup], sprak: Lang) -> Vec<Sak> {
    let (feil, _, _) = feilsteder(ord, fasit, sprak);
    let sak = |q, poeng, a: usize, b: usize, maalet: Vec<String>, andre, signaler| Sak {
        p: ord[a..b].iter().map(|o| o.p).fold(1.0, f32::min),
        signaler,
        sporsmal: q,
        merke: q.map(|n: usize| {
            let t = &sp[n].places[0];
            (ord.get(t.from).map_or(0, |o| o.start_ms), t.text.clone())
        }),
        poeng,
        fra: a,
        til: b,
        start_ms: ord[a.saturating_sub(1)].start_ms,
        slutt_ms: ord[b.min(ord.len() - 1)].end_ms,
        for_: join(&ord[a.saturating_sub(8)..a]),
        etter: join(&ord[b..(b + 6).min(ord.len())]),
        hoved: norm(&join(&ord[a..b]), sprak).join(" "),
        fasit: maalet.join(" "),
        andre,
    };
    let mut ut = Vec::new();
    let mut truffet = vec![false; feil.len()];
    for (n, q) in sp.iter().enumerate() {
        for t in &q.places {
            let mut her = Vec::new();
            for (i, f) in feil.iter().enumerate().filter(|(_, f)| treffer(t, f)) {
                truffet[i] = true;
                her.push(f);
            }
            let (a, b, maalet) = omraade(ord, t, &her, sprak);
            let andre = q
                .options
                .iter()
                .map(|x| med_forslag(ord, t, (a, b), &x.text, sprak).join(" "))
                .collect();
            ut.push(sak(
                Some(n),
                q.score,
                a,
                b,
                maalet,
                andre,
                t.signals.clone(),
            ));
        }
    }
    for (f, _) in feil.iter().zip(&truffet).filter(|(_, t)| !**t) {
        ut.push(sak(
            None,
            0.0,
            f.fra,
            f.til,
            norm(&f.fasit, sprak),
            vec![],
            vec![],
        ));
    }
    ut
}

#[derive(Debug, Serialize)]
pub struct Resultat {
    pub feilsteder: usize,
    pub fanget: usize,
    pub fanget_grenser: ConfidenceInterval,
    pub sporsmal: usize,
    pub sporsmal_om_feil: usize,
    pub treff_grenser: ConfidenceInterval,
    pub riktig_svar_i_valgene: usize,
    pub andel_ord_markert: f64,
    pub ordfeil_for: usize,
    /// Ordfeil igjen når brukeren velger riktig svar der det finnes blant valgene.
    pub ordfeil_etter: usize,
    pub ordfeil_etter_skriv_selv: usize,
}

pub fn maal(
    ord: &[HeardWord],
    fasit: &str,
    sp: &[DoubtGroup],
    maks: usize,
    grense: f32,
    sprak: Lang,
) -> Resultat {
    let (feil, ordfeil, _) = feilsteder(ord, fasit, sprak);
    let alle: Vec<&Doubt> = sp.iter().flat_map(|q| &q.places).collect();
    let fanget = feil
        .iter()
        .filter(|f| alle.iter().any(|t| treffer(t, f)))
        .count();
    // Under grensa blir stedet bare markert i teksten. Lista er sortert etter poeng.
    let over = sp.iter().take_while(|q| q.score >= grense).count();
    let stilt = &sp[..over.min(maks)];
    let mut om_feil = 0;
    let mut riktige = 0;
    let mut med_valg = ord.to_vec();
    let mut skriv = 0;
    for q in stilt {
        let truffet = q.places.iter().any(|t| feil.iter().any(|f| treffer(t, f)));
        om_feil += usize::from(truffet);
        let mut fant = false;
        for t in &q.places {
            // Hvert forslag prøves på plass i teksten. Det er riktig bare hvis feilene der
            // forsvinner helt; en bruker som hører lydbiten ville da valgt det.
            let her: Vec<&Feilsted> = feil.iter().filter(|f| treffer(t, f)).collect();
            if her.is_empty() {
                continue;
            }
            skriv += her.iter().map(|f| f.ordfeil).sum::<usize>();
            let (a, b, maalet) = omraade(ord, t, &her, sprak);
            for alt in &q.options {
                if med_forslag(ord, t, (a, b), &alt.text, sprak) == maalet {
                    fant = true;
                    for o in &mut med_valg[t.from..t.to] {
                        o.text.clear();
                    }
                    if t.from < t.to {
                        med_valg[t.from].text = alt.text.clone();
                    } else if t.from < ord.len() {
                        med_valg[t.from].text = format!("{} {}", alt.text, med_valg[t.from].text);
                    }
                    break;
                }
            }
        }
        riktige += usize::from(fant);
    }
    let etter = feilsteder(&med_valg, fasit, sprak).1;
    let mut merket = vec![false; ord.len()];
    for t in &alle {
        merket[t.from..t.to].fill(true);
    }
    Resultat {
        feilsteder: feil.len(),
        fanget,
        fanget_grenser: wilson_interval(fanget, feil.len(), 1.96),
        sporsmal: stilt.len(),
        sporsmal_om_feil: om_feil,
        treff_grenser: wilson_interval(om_feil, stilt.len(), 1.96),
        riktig_svar_i_valgene: riktige,
        andel_ord_markert: merket.iter().filter(|x| **x).count() as f64 / ord.len().max(1) as f64,
        ordfeil_for: ordfeil,
        ordfeil_etter: etter,
        ordfeil_etter_skriv_selv: ordfeil.saturating_sub(skriv),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sundayedit_lib::services::doubt::signals::{find, group};
    const NO: Lang = Lang::No;
    fn o(s: &str) -> Vec<HeardWord> {
        s.split(' ')
            .map(|w| HeardWord::new(w, 0, 1, 0.95))
            .collect()
    }
    #[test]
    fn riktig_svar_fjerner_feilen() {
        let h = o("i dag skal Skar snakke her");
        let q = group(find(&h, &o("i dag skal Oscar snakke her"), &[], NO));
        let r = maal(&h, "I dag skal Oscar snakke her.", &q, 15, 0.4, NO);
        assert_eq!((r.feilsteder, r.fanget, r.sporsmal_om_feil), (1, 1, 1));
        assert_eq!((r.ordfeil_for, r.ordfeil_etter), (1, 0));
    }
    #[test]
    fn unodig_sporsmaal_teller_mot() {
        let h = o("i dag skal Oscar snakke her");
        let q = group(find(&h, &o("i dag skal Skar snakke her"), &[], NO));
        let r = maal(&h, "I dag skal Oscar snakke her.", &q, 15, 0.4, NO);
        assert_eq!((r.sporsmal, r.sporsmal_om_feil, r.ordfeil_etter), (1, 0, 0));
    }
    #[test]
    fn feil_ingen_modell_oppdaget_blir_ikke_talt_som_fanget() {
        let h = o("vi sang en salme");
        let r = maal(
            &h,
            "vi sang en salve",
            &group(find(&h, &h, &[], NO)),
            15,
            0.4,
            NO,
        );
        assert_eq!((r.feilsteder, r.fanget), (1, 0));
    }
}

/// A two-sided confidence interval for a proportion (e.g. recall), 0..1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ConfidenceInterval {
    pub point: f32,
    pub lower: f32,
    pub upper: f32,
}

/// Wilson score interval for `successes` out of `n` Bernoulli trials.
///
/// `z` is the standard-normal quantile for the desired coverage (1.96 ≈ 95 %).
/// Unlike the textbook `p ± z·√(p(1-p)/n)` it stays inside `[0, 1]` and does not
/// collapse to a zero-width interval when `p` hits 0 or 1. `n == 0` yields the full
/// `[0, 1]` interval (no information).
pub fn wilson_interval(successes: usize, n: usize, z: f32) -> ConfidenceInterval {
    if n == 0 {
        return ConfidenceInterval {
            point: 0.0,
            lower: 0.0,
            upper: 1.0,
        };
    }
    let n_f = n as f32;
    let p = successes as f32 / n_f;
    let z2 = z * z;
    let denom = 1.0 + z2 / n_f;
    let centre = (p + z2 / (2.0 * n_f)) / denom;
    let margin = (z / denom) * ((p * (1.0 - p) / n_f) + z2 / (4.0 * n_f * n_f)).sqrt();
    ConfidenceInterval {
        point: p,
        lower: (centre - margin).clamp(0.0, 1.0),
        upper: (centre + margin).clamp(0.0, 1.0),
    }
}
