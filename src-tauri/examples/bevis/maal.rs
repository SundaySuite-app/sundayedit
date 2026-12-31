//! Måler spørsmålene mot en fasit.

use serde::Serialize;
use sundayedit_lib::services::asr::calibration::{ConfidenceInterval, wilson_interval};

use super::tekst::{Ord, Tok, sammenlign, tokens};
use super::tvil::{Sporsmal, Tvil};

#[derive(Debug, Serialize, Clone)]
pub struct Feilsted {
    pub fra: usize,
    pub til: usize,
    pub fasit: String,
    pub ordfeil: usize,
}

pub fn feilsteder(ord: &[Ord], fasit: &str) -> (Vec<Feilsted>, usize, usize) {
    let a = tokens(ord.iter().map(|o| o.tekst.as_str()));
    let b = tokens(fasit.split_whitespace());
    let s = sammenlign(&a, &b);
    let steder = s
        .ulike
        .iter()
        .map(|u| {
            let (fra, til) = if u.a.0 == u.a.1 {
                let i = a.get(u.a.0).map_or(ord.len(), |t| t.fra);
                (i, i)
            } else {
                (a[u.a.0].fra, a[u.a.1 - 1].til)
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
    (steder, s.feil(), b.len())
}

/// Treffer markeringen feilen? Et sted uten lengde må ligge inntil eller inne i det andre.
pub fn treffer(t: &Tvil, f: &Feilsted) -> bool {
    if t.fra == t.til || f.fra == f.til {
        t.fra <= f.til && f.fra <= t.til
    } else {
        t.fra < f.til && f.fra < t.til
    }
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

pub fn maal(ord: &[Ord], fasit: &str, sp: &[Sporsmal], maks: usize, grense: f32) -> Resultat {
    let (feil, ordfeil, _) = feilsteder(ord, fasit);
    let alle: Vec<&Tvil> = sp.iter().flat_map(|q| &q.steder).collect();
    let fanget = feil
        .iter()
        .filter(|f| alle.iter().any(|t| treffer(t, f)))
        .count();
    // Under grensa blir stedet bare markert i teksten. Lista er sortert etter poeng.
    let over = sp.iter().take_while(|q| q.poeng >= grense).count();
    let stilt = &sp[..over.min(maks)];
    let mut om_feil = 0;
    let mut riktige = 0;
    let mut med_valg = ord.to_vec();
    let mut skriv = 0;
    let norm = |s: &str| -> Vec<String> {
        tokens(s.split_whitespace())
            .into_iter()
            .map(|t| t.s)
            .collect()
    };
    for q in stilt {
        let truffet = q.steder.iter().any(|t| feil.iter().any(|f| treffer(t, f)));
        om_feil += usize::from(truffet);
        let mut fant = false;
        for t in &q.steder {
            // Hvert forslag prøves på plass i teksten. Det er riktig bare hvis feilene der
            // forsvinner helt; en bruker som hører lydbiten ville da valgt det.
            let her: Vec<&Feilsted> = feil.iter().filter(|f| treffer(t, f)).collect();
            if her.is_empty() {
                continue;
            }
            skriv += her.iter().map(|f| f.ordfeil).sum::<usize>();
            let (a, b) = (
                her.iter().map(|f| f.fra).min().unwrap().min(t.fra),
                her.iter().map(|f| f.til).max().unwrap().max(t.til),
            );
            let mut maalet = Vec::new();
            let mut i = a;
            while i <= b {
                if let Some(f) = her.iter().find(|f| f.fra == i) {
                    maalet.extend(norm(&f.fasit));
                    if f.til > f.fra {
                        i = f.til;
                        continue;
                    }
                }
                if i < b {
                    maalet.extend(norm(&ord[i].tekst));
                }
                i += 1;
            }
            for alt in &q.alternativer {
                let mut ny: Vec<String> = Vec::new();
                ord[a..t.fra].iter().for_each(|o| ny.extend(norm(&o.tekst)));
                ny.extend(norm(&alt.tekst));
                ord[t.til..b].iter().for_each(|o| ny.extend(norm(&o.tekst)));
                if ny == maalet {
                    fant = true;
                    for o in &mut med_valg[t.fra..t.til] {
                        o.tekst.clear();
                    }
                    if t.fra < t.til {
                        med_valg[t.fra].tekst = alt.tekst.clone();
                    } else if t.fra < ord.len() {
                        med_valg[t.fra].tekst = format!("{} {}", alt.tekst, med_valg[t.fra].tekst);
                    }
                    break;
                }
            }
        }
        riktige += usize::from(fant);
    }
    let etter = feilsteder(&med_valg, fasit).1;
    let mut merket = vec![false; ord.len()];
    for t in &alle {
        merket[t.fra..t.til].fill(true);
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
    use super::super::tvil::{finn, samle};
    use super::*;
    fn o(s: &str) -> Vec<Ord> {
        s.split(' ').map(|w| Ord::ny(w, 0, 1, 0.95)).collect()
    }
    #[test]
    fn riktig_svar_fjerner_feilen() {
        let h = o("i dag skal Skar snakke her");
        let q = samle(finn(&h, &o("i dag skal Oscar snakke her"), &[]));
        let r = maal(&h, "I dag skal Oscar snakke her.", &q, 15, 0.4);
        assert_eq!((r.feilsteder, r.fanget, r.sporsmal_om_feil), (1, 1, 1));
        assert_eq!((r.ordfeil_for, r.ordfeil_etter), (1, 0));
    }
    #[test]
    fn unodig_sporsmaal_teller_mot() {
        let h = o("i dag skal Oscar snakke her");
        let q = samle(finn(&h, &o("i dag skal Skar snakke her"), &[]));
        let r = maal(&h, "I dag skal Oscar snakke her.", &q, 15, 0.4);
        assert_eq!((r.sporsmal, r.sporsmal_om_feil, r.ordfeil_etter), (1, 0, 0));
    }
    #[test]
    fn feil_ingen_modell_oppdaget_blir_ikke_talt_som_fanget() {
        let h = o("vi sang en salme");
        let r = maal(&h, "vi sang en salve", &samle(finn(&h, &h, &[])), 15, 0.4);
        assert_eq!((r.feilsteder, r.fanget), (1, 0));
    }
}
