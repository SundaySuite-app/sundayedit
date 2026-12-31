//! Fase 2-beviset: finner AI-en feilene, og spør den om de riktige?
//!
//!   bevis lytt   <lydfil> <no|en> <utmappe> [ordliste.txt]
//!   bevis rettark <utmappe> <navn>        (HTML-ark der fasiten rettes for hånd)
//!   bevis maal   <utmappe> <fasit.txt> [--ordliste fil] [--tema "..."] [--modell fil.gguf]
//!
//! Alt skjer lokalt. Modellene leses fra BEVIS_MODELLER.

mod hvisk;
mod maal;
mod nemo;
mod ordliste;
mod sprak;
mod tekst;
mod tvil;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, atomic::AtomicBool};
use std::time::Instant;

use nemo::{Nemo, Res};
use serde_json::json;
use sundayedit_lib::services::asr::{
    AsrOptions, AsrProvider, local::LocalWhisperProvider, model::WhisperModel,
};
use tekst::Ord;

fn hjem() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
        .join("Library/Application Support/app.sundayedit")
}

fn modeller() -> PathBuf {
    std::env::var("BEVIS_MODELLER").map_or_else(|_| hjem().join("fase2"), PathBuf::from)
}

fn whisper(modell: PathBuf, wav: &Path, sprak: &str, ordliste: &[String]) -> Res<Vec<Ord>> {
    let p = LocalWhisperProvider {
        model: WhisperModel::LargeV3Turbo,
        model_path: modell,
    };
    let valg = AsrOptions {
        language: sprak.into(),
        priming_terms: ordliste.to_vec(),
        ..Default::default()
    };
    let t = p
        .transcribe(
            wav,
            &valg,
            Arc::new(|_| {}),
            Arc::new(AtomicBool::new(false)),
        )
        .map_err(|e| format!("{e:?}"))?;
    Ok(t.segments
        .into_iter()
        .flat_map(|s| s.words)
        .filter(|w| !w.text.trim().is_empty())
        .map(|w| Ord::ny(w.text.trim(), w.start_ms, w.end_ms, w.confidence / 100.0))
        .collect())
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
    let turbo = hjem().join("models/ggml-large-v3-turbo.bin");
    let mut tider = serde_json::Map::new();
    // BEVIS_BARE=forste kjører bare den ene lytteren om igjen.
    let bare = std::env::var("BEVIS_BARE").unwrap_or_default();
    let med = |navn: &str| bare.is_empty() || bare == navn;
    let mut lagre = |navn: &str, t: Instant, ord: &[Ord]| -> Res<()> {
        let s = t.elapsed().as_secs_f64();
        println!("{navn:<10} {s:6.1} s   {} ord", ord.len());
        tider.insert(navn.into(), json!(s));
        std::fs::write(
            ut.join(format!("{navn}.json")),
            serde_json::to_string_pretty(ord)?,
        )?;
        std::fs::write(ut.join(format!("{navn}.txt")), tvil::sett_sammen(ord))?;
        Ok(())
    };
    println!("opptak     {sek:6.1} s");
    if med("dagens") {
        let t = Instant::now();
        lagre("dagens", t, &whisper(turbo.clone(), &wav, sprak, &[])?)?;
    }
    if med("forste") {
        let t = Instant::now();
        let nb = if sprak == "no" {
            m.join("nb-whisper/ggml-model-q5_0.bin")
        } else {
            turbo
        };
        lagre("forste", t, &hvisk::lytt(&nb, &pcm, sprak, &ordliste)?)?;
    }
    if !med("andre") {
        return Ok(());
    }
    let env = ort::init().with_telemetry(false).build()?;
    let t = Instant::now();
    let pia = m.join("pianissimo");
    let mut n = if sprak == "no" {
        Nemo::pianissimo(&env, &pia, &ordliste)?
    } else {
        Nemo::parakeet(&env, &pia.join("nemo128.onnx"), &m.join("parakeet/modell"))?
    };
    let ord = n.lytt(&pcm)?;
    lagre("andre", t, &ord)?;
    std::fs::write(
        ut.join("tider.json"),
        serde_json::to_string_pretty(
            &json!({"opptak_sek": sek, "sprak": sprak, "modeller": tider}),
        )?,
    )?;
    Ok(())
}

fn les(p: PathBuf) -> Res<Vec<Ord>> {
    Ok(serde_json::from_str(&std::fs::read_to_string(p)?)?)
}

fn maal_opptak(a: &[String]) -> Res<()> {
    let [mappe, fasit, ..] = a else {
        return Err(
            "bruk: bevis maal <utmappe> <fasit.txt> [--ordliste fil] [--tema t] [--modell gguf]"
                .into(),
        );
    };
    let flagg = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1));
    let mappe = Path::new(mappe);
    let tider = std::fs::read_to_string(mappe.join("tider.json"))?;
    let tider: serde_json::Value = serde_json::from_str(&tider)?;
    tekst::sett_engelsk(tider["sprak"] == "en");
    let fasit = std::fs::read_to_string(fasit)?;
    let ordliste = les_liste(flagg("--ordliste"))?;
    let dagens = les(mappe.join("dagens.json"))?;
    let andre = les(mappe.join("andre.json"))?;
    let forste = mappe.join("forste.json");
    let mut hoved = if forste.exists() {
        les(forste)?
    } else {
        dagens.clone()
    };
    let mut nr2 = andre.clone();
    if flagg("--hoved").is_some_and(|x| x == "andre") {
        std::mem::swap(&mut hoved, &mut nr2);
    }
    let wer = |o: &[Ord]| {
        let (_, f, n) = maal::feilsteder(o, &fasit);
        json!({"ordfeil": f, "ord": n, "prosent": (1000.0 * f as f64 / n.max(1) as f64).round() / 10.0})
    };
    let mut sp = tvil::samle(tvil::finn(&hoved, &nr2, &ordliste));
    let mut sek = 0.0;
    if let Some(m) = flagg("--modell") {
        let t = Instant::now();
        let tjener = sprak::Tjener::start(
            &modeller().join("llama/ut/llama-b13841/llama-server"),
            Path::new(m),
        )?;
        tjener.vurder(&hoved, flagg("--tema").map_or("", |s| s), &mut sp)?;
        sek = t.elapsed().as_secs_f64();
    }
    if let Some(ut) = flagg("--avvik") {
        let (feil, _, _) = maal::feilsteder(&hoved, &fasit);
        let liste: Vec<_> = feil
            .iter()
            .map(|f| {
                let q = sp
                    .iter()
                    .find(|q| q.steder.iter().any(|t| maal::treffer(t, f)));
                let t = q.and_then(|q| q.steder.iter().find(|t| maal::treffer(t, f)));
                let o = &hoved[f.fra.min(hoved.len() - 1)];
                json!({
                    "ms": o.start_ms, "ordfeil": f.ordfeil,
                    "for": tvil::sett_sammen(&hoved[f.fra.saturating_sub(7)..f.fra]),
                    "hoved": tvil::sett_sammen(&hoved[f.fra..f.til]), "fasit": f.fasit,
                    "etter": tvil::sett_sammen(&hoved[f.til..(f.til + 5).min(hoved.len())]),
                    "tvil": t.map(|t| json!({"tekst": t.tekst, "valg": t.alternativer,
                        "signaler": t.signaler, "poeng": q.map(|q| q.poeng)})),
                })
            })
            .collect();
        std::fs::write(ut, serde_json::to_string_pretty(&liste)?)?;
    }
    let grense: f32 = flagg("--grense").map_or(Ok(0.4), |g| g.parse())?;
    let r = maal::maal(&hoved, &fasit, &sp, 15, grense);
    let vis: Vec<_> = sp
        .iter()
        .take(r.sporsmal)
        .map(|q| {
            json!({"star": q.steder[0].tekst, "steder": q.steder.len(), "poeng": q.poeng,
                "tid_ms": hoved.get(q.steder[0].fra).map(|o| o.start_ms),
                "signaler": q.steder[0].signaler, "valg": q.alternativer})
        })
        .collect();
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "dagens": wer(&dagens), "hoved": wer(&hoved), "andre": wer(&nr2),
            "maal": r, "sprakmodell_sek": sek, "sporsmal": vis,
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
    let f = mappe.join("forste.json");
    let ord = les(if f.exists() {
        f
    } else {
        mappe.join("dagens.json")
    })?;
    let mut biter: Vec<&[Ord]> = Vec::new();
    let mut fra = 0;
    for i in 0..ord.len() {
        let n = i + 1 - fra;
        let slutt = ord[i].tekst.ends_with(['.', '?', '!']);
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
                .map_or(b[b.len() - 1].slutt_ms + 600, |n| n[0].start_ms);
            json!({"a": b[0].start_ms, "b": til, "t": tvil::sett_sammen(b)})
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
