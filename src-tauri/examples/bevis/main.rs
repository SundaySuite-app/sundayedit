//! Fase 2-beviset: finner AI-en feilene, og spør den om de riktige?
//!
//!   bevis lytt   <lydfil> <no|en> <utmappe> [ordliste.txt]
//!   bevis rettark <utmappe> <navn>        (HTML-ark der fasiten rettes for hånd)
//!   bevis maal   <utmappe> <fasit.txt> [--ordliste fil]
//!
//! Alt skjer lokalt. Modellene leses fra BEVIS_MODELLER.

mod maal;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, atomic::AtomicBool};
use std::time::Instant;

use serde::Deserialize;
use serde_json::json;
use sundayedit_lib::services::asr::{
    AsrOptions, chunks::Heard, chunks::tidy_times, first, packs, second::SecondListener,
};
use sundayedit_lib::services::doubt::{HeardWord, gaps, join, signals, text::Lang};
use sundayedit_lib::services::voices;

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn modeller() -> PathBuf {
    std::env::var("BEVIS_MODELLER").map_or_else(
        |_| {
            PathBuf::from(std::env::var("HOME").unwrap_or_default())
                .join("Library/Application Support/app.sundayedit/models")
        },
        PathBuf::from,
    )
}

fn les_liste(p: Option<&String>) -> Res<Vec<String>> {
    Ok(match p {
        Some(p) => std::fs::read_to_string(p)?
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect(),
        None => vec![],
    })
}

fn lytt(a: &[String]) -> Res<()> {
    let [lyd, sprak, ut, resten @ ..] = a else {
        return Err("bruk: bevis lytt <lydfil> <no|en> <utmappe> [ordliste.txt]".into());
    };
    let ordliste = les_liste(resten.first())?;
    let ut = Path::new(ut);
    std::fs::create_dir_all(ut)?;
    let wav = ut.join("lyd.wav");
    let ok = Command::new("ffmpeg")
        .args([
            "-v", "error", "-y", "-i", lyd, "-vn", "-ac", "1", "-ar", "16000",
        ])
        .arg(&wav)
        .status()?;
    if !ok.success() {
        return Err("ffmpeg klarte ikke å lese lydfila".into());
    }
    let pcm: Vec<f32> = hound::WavReader::open(&wav)?
        .samples::<i16>()
        .map(|s| s.map(|v| f32::from(v) / 32768.0))
        .collect::<Result<_, _>>()?;
    let sek = pcm.len() as f64 / 16000.0;
    let m = modeller();
    let mut tider = serde_json::Map::new();
    // BEVIS_BARE=forste kjører bare den ene lytteren om igjen.
    let bare = std::env::var("BEVIS_BARE").unwrap_or_default();
    let med = |navn: &str| bare.is_empty() || bare == navn;
    let mut lagre = |navn: &str, t: Instant, ord: &[HeardWord]| -> Res<()> {
        let s = t.elapsed().as_secs_f64();
        println!("{navn:<10} {s:6.1} s   {} ord", ord.len());
        tider.insert(navn.into(), json!(s));
        std::fs::write(
            ut.join(format!("{navn}.json")),
            serde_json::to_string_pretty(ord)?,
        )?;
        std::fs::write(ut.join(format!("{navn}.txt")), join(ord))?;
        Ok(())
    };
    println!("opptak     {sek:6.1} s");
    let stopp = Arc::new(AtomicBool::new(false));
    if med("forste") {
        let t = Instant::now();
        let valg = AsrOptions {
            language: sprak.clone(),
            priming_terms: ordliste.clone(),
            ..Default::default()
        };
        let ord = first::listen(
            &packs::whisper_model(&m, sprak),
            &pcm,
            &valg,
            Heard::default(),
            None,
            &|_, _| {},
            &stopp,
        )?;
        lagre("forste", t, &ord)?;
    }
    if med("talere") {
        let t = Instant::now();
        let turer = voices::find_turns(
            &packs::segmentation_model(&m),
            &packs::voice_model(&m),
            &pcm,
            None,
            &|_| {},
            &stopp,
        )?;
        println!(
            "talere     {:6.1} s   {} turer",
            t.elapsed().as_secs_f64(),
            turer.len()
        );
        std::fs::write(
            ut.join("talere.json"),
            serde_json::to_string_pretty(&turer)?,
        )?;
    }
    if !med("andre") {
        return Ok(());
    }
    let t = Instant::now();
    let mut n = if sprak != "en" {
        SecondListener::pianissimo(&packs::pianissimo_dir(&m), sprak == "nn", &ordliste)?
    } else {
        SecondListener::parakeet(&packs::mel_model(&m), &packs::parakeet_dir(&m))?
    };
    let ord = n.listen(&pcm, Heard::default(), None, &|_, _| {}, &stopp)?;
    lagre("andre", t, &ord)?;
    std::fs::write(
        ut.join("tider.json"),
        serde_json::to_string_pretty(
            &json!({"opptak_sek": sek, "sprak": sprak, "modeller": tider}),
        )?,
    )?;
    Ok(())
}

/// Leser også filene fra fase 2, som har norske nøkler.
#[derive(Deserialize)]
struct Lagret {
    #[serde(alias = "tekst")]
    text: String,
    start_ms: i64,
    #[serde(alias = "slutt_ms")]
    end_ms: i64,
    p: f32,
}

fn les(p: PathBuf) -> Res<Vec<HeardWord>> {
    let ord: Vec<Lagret> = serde_json::from_str(&std::fs::read_to_string(p)?)?;
    Ok(ord
        .into_iter()
        .map(|o| HeardWord::new(o.text, o.start_ms, o.end_ms, o.p))
        .collect())
}

fn maal_opptak(a: &[String]) -> Res<()> {
    let [mappe, fasit, ..] = a else {
        return Err("bruk: bevis maal <utmappe> <fasit.txt> [--ordliste fil]".into());
    };
    let flagg = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1));
    let mappe = Path::new(mappe);
    let tider = std::fs::read_to_string(mappe.join("tider.json"))?;
    let tider: serde_json::Value = serde_json::from_str(&tider)?;
    let sprak = Lang::from_code(tider["sprak"].as_str().unwrap_or("no"));
    let fasit = std::fs::read_to_string(fasit)?;
    let ordliste = les_liste(flagg("--ordliste"))?;
    let mut hoved = les(mappe.join("forste.json"))?;
    let andre = les(mappe.join("andre.json"))?;
    let mut nr2 = andre;
    if flagg("--hoved").is_some_and(|x| x == "andre") {
        std::mem::swap(&mut hoved, &mut nr2);
    }
    let wer = |o: &[HeardWord]| {
        let (_, f, n) = maal::feilsteder(o, &fasit, sprak);
        json!({"ordfeil": f, "ord": n, "prosent": (1000.0 * f as f64 / n.max(1) as f64).round() / 10.0})
    };
    // Som i appen: hullene fylles, så finnes tvilen.
    let (hoved, fylt) = if flagg("--hull").is_some_and(|x| x == "nei") {
        tidy_times(&mut hoved);
        (hoved, vec![])
    } else {
        let f = gaps::fill(&hoved, &nr2, sprak);
        (f.words, f.places)
    };
    let tvil = signals::find_filled(&hoved, &fylt, &nr2, &ordliste, sprak);
    // Hvert fylt sted: tiden, hva som ble satt inn, og hva den første lytteren skrev der.
    let hull: Vec<_> = tvil
        .iter()
        .filter(|t| t.signals.contains(&signals::DoubtSignal::Filled))
        .map(|t| json!({"tid_ms": hoved[t.from].start_ms, "inn": t.text}))
        .collect();
    let sp = signals::group(tvil);
    if let Some(ut) = flagg("--saker") {
        std::fs::write(
            ut,
            serde_json::to_string_pretty(&maal::saker(&hoved, &fasit, &sp, sprak))?,
        )?;
    }
    let grense: f32 = flagg("--grense").map_or(Ok(0.4), |g| g.parse())?;
    let r = maal::maal(&hoved, &fasit, &sp, 15, grense, sprak);
    let vis: Vec<_> = sp
        .iter()
        .take(r.sporsmal)
        .map(|q| {
            json!({"star": q.places[0].text, "steder": q.places.len(), "poeng": q.score,
                "tid_ms": hoved.get(q.places[0].from).map(|o| o.start_ms),
                "signaler": q.places[0].signals, "valg": q.options})
        })
        .collect();
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "hoved": wer(&hoved), "andre": wer(&nr2), "hull_fylt": fylt.len(), "hull": hull,
            // Ord som fikk under 30 ms: tidene rundt et fylt sted gikk ikke opp.
            "korte_ord": hoved.iter().filter(|o| o.end_ms - o.start_ms < 30).count(),
            "korte_fylte_ord": fylt.iter().flat_map(|&(a, b)| &hoved[a..b])
                .filter(|o| o.end_ms - o.start_ms < 30).count(),
            "maal": r, "sporsmal": vis,
        }))?
    );
    Ok(())
}

/// Lager arket fasiten rettes i. Tvilen merkes med vilje ikke: da ville den som retter,
/// sett best etter akkurat der programmet allerede leter, og målingen blitt for snill.
fn rettark(a: &[String]) -> Res<()> {
    let [mappe, navn, ..] = a else {
        return Err("bruk: bevis rettark <utmappe> <navn>".into());
    };
    let mappe = Path::new(mappe);
    let ord = les(mappe.join("forste.json"))?;
    let mut biter: Vec<&[HeardWord]> = Vec::new();
    let mut fra = 0;
    for i in 0..ord.len() {
        let n = i + 1 - fra;
        let slutt = ord[i].text.ends_with(['.', '?', '!']);
        if (slutt && n >= 6) || n >= 28 || i + 1 == ord.len() {
            biter.push(&ord[fra..=i]);
            fra = i + 1;
        }
    }
    let data: Vec<_> = biter
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let til = biter
                .get(i + 1)
                .map_or(b[b.len() - 1].end_ms + 600, |n| n[0].start_ms);
            json!({"a": b[0].start_ms, "b": til, "t": join(b)})
        })
        .collect();
    let html = include_str!("rettark.html")
        .replace(
            "__NAVN__",
            &serde_json::to_string(navn)?.replace('<', "\\u003c"),
        )
        .replace(
            "__DATA__",
            &serde_json::to_string(&data)?.replace('<', "\\u003c"),
        );
    let ut = mappe.join("rettark.html");
    std::fs::write(&ut, html)?;
    println!("{}", ut.display());
    Ok(())
}

fn main() -> Res<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("lytt") => lytt(&a[1..]),
        Some("maal") => maal_opptak(&a[1..]),
        Some("rettark") => rettark(&a[1..]),
        _ => Err("bruk: bevis lytt … | bevis maal …".into()),
    }
}
