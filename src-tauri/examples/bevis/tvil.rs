//! Finner tvilen i en transkripsjon, samler like tilfeller og rangerer dem.
//! Bare rene funksjoner: ingen modeller, ingen filer. Endrer aldri teksten.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::tekst::{Ord, Tok, likhet, lyd, sammenlign, tokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kilde {
    Hort,
    Ordliste,
    Ai,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Signal {
    Uenige,
    LavSikkerhet,
    LignerOrdliste,
    UlikSkrivemaate,
    Tall,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Alternativ {
    pub tekst: String,
    pub kilde: Kilde,
}

/// Ett sted i teksten. `fra == til` betyr at det kan mangle ord foran `fra`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tvil {
    pub fra: usize,
    pub til: usize,
    pub tekst: String,
    pub alternativer: Vec<Alternativ>,
    pub signaler: Vec<Signal>,
    pub poeng: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sporsmal {
    pub steder: Vec<Tvil>,
    pub alternativer: Vec<Alternativ>,
    pub poeng: f32,
}

pub fn sett_sammen(ord: &[Ord]) -> String {
    ord.iter()
        .map(|o| o.tekst.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

fn uten_kanter(s: &str) -> String {
    s.trim_matches(|c: char| !c.is_alphanumeric()).to_string()
}

fn setningsstart(ord: &[Ord], i: usize) -> bool {
    i == 0 || ord[i - 1].tekst.ends_with(['.', '!', '?', ':'])
}

/// Småord og fyllord. Er bare slike ord ulike, betyr det sjelden noe for den som leser.
pub fn smaaord(s: &str) -> bool {
    matches!(
        s,
        "og" | "å" | "ja" | "jo" | "da" | "så" | "altså" | "at" | "det" | "den" | "er" | "en"
            | "et" | "i" | "på" | "som" | "vi" | "du" | "jeg" | "nå" | "liksom" | "av"
            // engelsk
            | "and" | "so" | "the" | "a" | "an" | "that" | "this" | "you" | "know" | "like"
            | "well" | "right" | "yeah" | "but" | "is" | "are" | "of" | "to" | "in" | "it"
            | "think" | "or" | "as" | "oh" | "okay" | "just" | "there" | "we" | "mean"
            | "have" | "had" | "do" | "did" | "does" | "my" | "me" | "he" | "she" | "they"
            | "them" | "be" | "was" | "were" | "how" | "if" | "with" | "by" | "from" | "about"
            | "will" | "going" | "really" | "actually" | "now" | "some" | "here" | "our" | "your"
            | "their" | "these" | "those" | "which" | "who" | "when" | "because" | "us" | "am"
            | "would" | "maybe" | "quite" | "thanks" | "thank"
            | "what" | "on" | "at" | "for" | "sort" | "kind" | "then" | "also" | "very"
    )
}

pub fn bare_smaaord(a: &str, b: &str) -> bool {
    tokens(a.split_whitespace())
        .iter()
        .chain(&tokens(b.split_whitespace()))
        .all(|t| smaaord(&t.s))
}

/// Merker et sted der lytterne er enige om ordet, men skriver det ulikt.
const SKRIVEMAATE: f32 = -1.0;

pub fn finn(hoved: &[Ord], andre: &[Ord], ordliste: &[String]) -> Vec<Tvil> {
    let a = tokens(hoved.iter().map(|o| o.tekst.as_str()));
    let b = tokens(andre.iter().map(|o| o.tekst.as_str()));
    let mut ut: Vec<Tvil> = Vec::new();
    uenighet(hoved, andre, &a, &b, &mut ut);
    lav_sikkerhet(hoved, &mut ut);
    fra_ordliste(hoved, ordliste, &mut ut);
    // Hørte begge det samme vanlige ordet, og er de sikre, er «large» neppe «Charge».
    let uenig: Vec<(usize, usize)> = ut
        .iter()
        .filter(|t| t.signaler.contains(&Signal::Uenige))
        .map(|t| (t.fra, t.til))
        .collect();
    ut.retain(|t| {
        let smaa = hoved[t.fra..t.til]
            .iter()
            .all(|o| o.tekst.chars().next().is_some_and(char::is_lowercase));
        let sikker = hoved[t.fra..t.til].iter().all(|o| o.p > 0.6);
        let en = t.til == t.fra + 1;
        !(t.signaler.contains(&Signal::LignerOrdliste)
            && en
            && smaa
            && sikker
            && !uenig.iter().any(|u| u.0 < t.til && t.fra < u.1))
    });
    ulik_skrivemaate(hoved, &mut ut);
    let mut ut = slaa_sammen(hoved, ut);
    for t in &mut ut {
        t.poeng = poeng(hoved, t);
        // Står navnet alt slik brukeren har skrevet det i ordlista, er det bekreftet.
        if ordliste
            .iter()
            .any(|o| o.to_lowercase() == t.tekst.to_lowercase())
        {
            t.poeng = t.poeng.min(0.1);
        }
    }
    ut
}

fn uenighet(hoved: &[Ord], andre: &[Ord], a: &[Tok], b: &[Tok], ut: &mut Vec<Tvil>) {
    for u in sammenlign(a, b).ulike {
        let ta: Vec<&str> = a[u.a.0..u.a.1].iter().map(|t| t.s.as_str()).collect();
        let tb: Vec<&str> = b[u.b.0..u.b.1].iter().map(|t| t.s.as_str()).collect();
        // Bare ulik skrivemåte: «menighets rådet» / «menighetsrådet», «organisation» /
        // «organization». Navn som høres like ut, er derimot verdt å spørre om.
        let (la, lb) = (lyd(&ta.concat()), lyd(&tb.concat()));
        let (fra, til) = if u.a.0 == u.a.1 {
            let i = a.get(u.a.0).map_or(hoved.len(), |t| t.fra);
            (i, i)
        } else {
            (a[u.a.0].fra, a[u.a.1 - 1].til)
        };
        let alt = if u.b.0 == u.b.1 {
            String::new()
        } else {
            uten_kanter(&sett_sammen(&andre[b[u.b.0].fra..b[u.b.1 - 1].til]))
        };
        let navn = (fra..til).any(|i| {
            !setningsstart(hoved, i)
                && hoved[i]
                    .tekst
                    .chars()
                    .next()
                    .is_some_and(char::is_uppercase)
        });
        let bare_deling = ta.concat() == tb.concat() || (la == lb && !navn);
        let mut signaler = vec![Signal::Uenige];
        let tall = |v: &[&str]| v.iter().any(|s| s.chars().any(|c| c.is_ascii_digit()));
        if tall(&ta) || tall(&tb) {
            signaler.push(Signal::Tall);
        }
        ut.push(Tvil {
            fra,
            til,
            tekst: uten_kanter(&sett_sammen(&hoved[fra..til])),
            alternativer: vec![Alternativ {
                tekst: alt,
                kilde: Kilde::Hort,
            }],
            signaler,
            poeng: if bare_deling { SKRIVEMAATE } else { 0.0 },
        });
    }
}

/// Grensen settes etter opptaket: de minst sikre ordene i akkurat denne teksten.
fn lav_sikkerhet(hoved: &[Ord], ut: &mut Vec<Tvil>) {
    let mut p: Vec<f32> = hoved.iter().map(|o| o.p).collect();
    p.sort_by(f32::total_cmp);
    let grense = p.get(p.len() * 6 / 100).copied().unwrap_or(0.0).min(0.6);
    for (i, o) in hoved.iter().enumerate() {
        let s = uten_kanter(&o.tekst).to_lowercase();
        if o.p < grense && !s.is_empty() && !smaaord(&s) {
            ut.push(Tvil {
                fra: i,
                til: i + 1,
                tekst: uten_kanter(&o.tekst),
                alternativer: vec![],
                signaler: vec![Signal::LavSikkerhet],
                poeng: 0.0,
            });
        }
    }
}

fn fra_ordliste(hoved: &[Ord], ordliste: &[String], ut: &mut Vec<Tvil>) {
    for navn in ordliste {
        let n = navn.split_whitespace().count();
        let nl = lyd(navn);
        let liten = navn.to_lowercase();
        if nl.chars().count() < 3 {
            continue;
        }
        // Også ett ord mer: «romer brevet» for «Romerbrevet».
        for lengde in [n, n + 1] {
            for i in 0..hoved.len().saturating_sub(lengde - 1) {
                let t = uten_kanter(&sett_sammen(&hoved[i..i + lengde]));
                let l = t.to_lowercase();
                let genitiv = l.strip_suffix('s').is_some_and(|x| x == liten);
                if l == liten || genitiv || l.is_empty() {
                    continue;
                }
                let nok = likhet(&lyd(&t), &nl);
                let skrift = likhet(&l.replace(' ', ""), &liten.replace(' ', ""));
                let krav = if nl.chars().count() <= 4 { 0.99 } else { 0.8 };
                // Et ekstra naboord må gjøre treffet bedre, ellers hører det ikke med.
                let uten_nabo = lengde == n
                    || [i, i + 1]
                        .iter()
                        .all(|&k| nok > likhet(&lyd(&sett_sammen(&hoved[k..k + n])), &nl));
                if nok >= krav && skrift >= 0.5 && uten_nabo {
                    ut.push(Tvil {
                        fra: i,
                        til: i + lengde,
                        tekst: t,
                        alternativer: vec![Alternativ {
                            tekst: navn.clone(),
                            kilde: Kilde::Ordliste,
                        }],
                        signaler: vec![Signal::LignerOrdliste],
                        poeng: 0.0,
                    });
                }
            }
        }
    }
}

/// Samme navn skrevet på to måter i samme opptak.
fn ulik_skrivemaate(hoved: &[Ord], ut: &mut Vec<Tvil>) {
    let mut navn: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, o) in hoved.iter().enumerate() {
        let s = uten_kanter(&o.tekst);
        let stor = s.chars().next().is_some_and(char::is_uppercase);
        if stor && !setningsstart(hoved, i) && s.chars().count() > 3 {
            navn.entry(s).or_default().push(i);
        }
    }
    let mut former: Vec<_> = navn.into_iter().collect();
    former.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
    for x in 1..former.len() {
        for y in 0..x {
            let (vanlig, sjelden) = (&former[y].0, &former[x].0);
            let genitiv = format!("{vanlig}s") == *sjelden || format!("{sjelden}s") == *vanlig;
            if !genitiv && lyd(vanlig) == lyd(sjelden) {
                for &i in &former[x].1 {
                    ut.push(Tvil {
                        fra: i,
                        til: i + 1,
                        tekst: sjelden.clone(),
                        alternativer: vec![Alternativ {
                            tekst: vanlig.clone(),
                            kilde: Kilde::Hort,
                        }],
                        signaler: vec![Signal::UlikSkrivemaate],
                        poeng: 0.0,
                    });
                }
                break;
            }
        }
    }
}

fn slaa_sammen(hoved: &[Ord], mut t: Vec<Tvil>) -> Vec<Tvil> {
    t.sort_by_key(|t| (t.fra, t.til));
    let mut ut: Vec<Tvil> = Vec::new();
    for n in t {
        if let Some(s) = ut.last_mut().filter(|s| n.fra < s.til) {
            let samme = (s.fra, s.til) == (n.fra, n.til);
            // Et forslag passer bare til akkurat sitt eget område. Utvides området, bygges
            // forslagene ut med ordene rundt.
            let (fra, til) = (s.fra.min(n.fra), s.til.max(n.til));
            let bygg = |v: &Tvil| -> Vec<Alternativ> {
                v.alternativer
                    .iter()
                    .map(|a| Alternativ {
                        tekst: [
                            sett_sammen(&hoved[fra..v.fra]),
                            a.tekst.clone(),
                            sett_sammen(&hoved[v.til..til]),
                        ]
                        .iter()
                        .filter(|s| !s.is_empty())
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(" "),
                        kilde: a.kilde,
                    })
                    .collect()
            };
            if samme {
                s.alternativer.extend(n.alternativer.clone());
            } else {
                let mut a = bygg(s);
                a.extend(bygg(&n));
                s.alternativer = a;
                (s.fra, s.til) = (fra, til);
                s.tekst = uten_kanter(&sett_sammen(&hoved[fra..til]));
            }
            s.signaler.extend(n.signaler);
            s.poeng = s.poeng.min(n.poeng);
        } else {
            ut.push(n);
        }
    }
    for t in &mut ut {
        let mut sett = HashSet::from([t.tekst.to_lowercase()]);
        t.alternativer
            .retain(|a| sett.insert(a.tekst.to_lowercase()));
        let mut sig = HashSet::new();
        t.signaler.retain(|s| sig.insert(*s));
    }
    ut
}

/// Hvor sannsynlig det er at stedet er feil og at feilen betyr noe. 0..1
fn poeng(hoved: &[Ord], t: &Tvil) -> f32 {
    if t.poeng < 0.0 {
        return 0.05; // bare orddeling
    }
    let har = |s| t.signaler.contains(&s);
    let p = if t.fra == t.til {
        1.0
    } else {
        hoved[t.fra..t.til].iter().map(|o| o.p).fold(1.0, f32::min)
    };
    let mut x: f32 = 0.0;
    if har(Signal::Uenige) {
        x += 0.45;
    }
    x += 0.3 * (1.0 - p);
    if har(Signal::LignerOrdliste) {
        x += 0.35;
    }
    if har(Signal::UlikSkrivemaate) {
        x += 0.2;
    }
    if har(Signal::Tall) {
        x += 0.1;
    }
    let navn = |s: &str| {
        s.split(' ')
            .any(|o| o.chars().next().is_some_and(char::is_uppercase))
    };
    if t.fra < t.til && !setningsstart(hoved, t.fra) && navn(&t.tekst) {
        x += 0.1;
    }
    // Markeres i teksten, men er ikke verdt et spørsmål. «ikke» er med vilje ikke et småord.
    let bare_smaa = if t.alternativer.is_empty() {
        bare_smaaord(&t.tekst, "")
    } else {
        t.alternativer
            .iter()
            .all(|a| bare_smaaord(&t.tekst, &a.tekst))
    };
    if bare_smaa {
        x -= 0.4;
    }
    // Korte ord og ren innsetting/utelatelse er som regel uviktig for den som leser.
    let lengst = t
        .alternativer
        .iter()
        .map(|a| a.tekst.chars().count())
        .chain([t.tekst.chars().count()])
        .max()
        .unwrap_or(0);
    if lengst <= 3 {
        x -= 0.2;
    }
    if t.fra == t.til || t.alternativer.iter().all(|a| a.tekst.is_empty()) && har(Signal::Uenige) {
        x -= 0.1;
    }
    x.clamp(0.0, 1.0)
}

/// Like tilfeller blir ett spørsmål: «Skar → Oscar × 12».
pub fn samle(tvil: Vec<Tvil>) -> Vec<Sporsmal> {
    let mut grupper: Vec<(String, Sporsmal)> = Vec::new();
    for t in tvil {
        let forste = t.alternativer.first().map_or("", |a| a.tekst.as_str());
        // Et navn er ett spørsmål uansett hva den andre hørte. Andre ord må ha samme forslag.
        let navn = t.tekst.chars().next().is_some_and(char::is_uppercase);
        let n = if t.tekst.is_empty() {
            format!("+{}", t.fra)
        } else if navn {
            t.tekst.to_lowercase()
        } else {
            format!("{}|{}", t.tekst.to_lowercase(), forste.to_lowercase())
        };
        if let Some((_, s)) = grupper.iter_mut().find(|(k, _)| *k == n) {
            let har: HashSet<String> = s
                .alternativer
                .iter()
                .map(|a| a.tekst.to_lowercase())
                .collect();
            s.alternativer.extend(
                t.alternativer
                    .iter()
                    .filter(|a| !har.contains(&a.tekst.to_lowercase()))
                    .cloned(),
            );
            // Samme feil mange steder er viktigere, men bare når det finnes noe å velge.
            let mer = if t.alternativer.is_empty() { 0.0 } else { 0.05 };
            s.poeng = s.poeng.max(t.poeng) + mer;
            s.steder.push(t);
        } else {
            grupper.push((
                n,
                Sporsmal {
                    alternativer: t.alternativer.clone(),
                    poeng: t.poeng,
                    steder: vec![t],
                },
            ));
        }
    }
    let mut ut: Vec<Sporsmal> = grupper.into_iter().map(|g| g.1).collect();
    ut.sort_by(|a, b| b.poeng.total_cmp(&a.poeng));
    ut
}

#[cfg(test)]
mod tests {
    use super::*;
    fn o(s: &str) -> Vec<Ord> {
        s.split(' ')
            .enumerate()
            .map(|(i, w)| Ord::ny(w, i as i64 * 300, i as i64 * 300 + 280, 0.95))
            .collect()
    }
    #[test]
    fn uenighet_gir_forslag_og_like_blir_ett_sporsmaal() {
        let a = o("i dag skal Skar snakke og så synger Skar til slutt");
        let b = o("i dag skal Oscar snakke og så synger Oscar til slutt");
        let q = samle(finn(&a, &b, &[]));
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].steder.len(), 2);
        assert_eq!(q[0].alternativer[0].tekst, "Oscar");
        assert_eq!(q[0].alternativer[0].kilde, Kilde::Hort);
    }
    #[test]
    fn ordlista_foreslaar_men_ikke_naar_ordet_alt_er_rett() {
        let l = ["Romerbrevet".to_string()];
        let a = o("vi leser fra romer brevet i dag");
        let t = finn(&a, &a, &l);
        assert_eq!(t.len(), 1);
        assert_eq!((t[0].fra, t[0].til), (3, 5));
        assert_eq!(t[0].alternativer[0].tekst, "Romerbrevet");
        let r = o("vi leser fra Romerbrevet, og Romerbrevets forfatter");
        assert!(finn(&r, &r, &l).is_empty());
    }
    #[test]
    fn navn_som_alt_staar_i_ordlista_blir_ikke_spurt_om() {
        let l = ["DTEK".to_string()];
        let t = finn(&o("vi jobber i DTEK nå"), &o("vi jobber i detek nå"), &l);
        assert!(t.iter().all(|t| t.poeng <= 0.1));
        let t = finn(&o("vi jobber i Ditek nå"), &o("vi jobber i DTEC nå"), &[]);
        assert!(t[0].poeng >= 0.4);
    }
    #[test]
    fn ulik_skrivemaate_av_vanlige_ord_er_ikke_et_sporsmaal() {
        let t = finn(
            &o("en stor organisation her"),
            &o("en stor organization her"),
            &[],
        );
        assert!(t.iter().all(|t| t.poeng < 0.4));
    }
    #[test]
    fn like_tekster_gir_ingen_tvil() {
        let a = o("det kom 14 000 mennesker");
        let b = o("det kom fjorten tusen mennesker");
        assert!(finn(&a, &b, &[]).is_empty());
    }
    #[test]
    fn manglende_ord_blir_et_sted_uten_lengde() {
        let t = finn(&o("jeg er sikker"), &o("jeg er ikke sikker"), &[]);
        assert_eq!((t[0].fra, t[0].til), (2, 2));
        assert_eq!(t[0].alternativer[0].tekst, "ikke");
    }
}
