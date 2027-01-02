//! Translation with the real model. Needs the model and `llama-server`:
//! `SE_MODELS=… SUNDAYEDIT_LLAMA=… SE_PROJECT=… cargo test --test translate_run -- --ignored
//!  --nocapture`

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use sundayedit_lib::services::asr::packs::translation_model;
use sundayedit_lib::services::llm::{ChildSlot, Server, server_path};
use sundayedit_lib::services::{project_file, translate};

#[tokio::test]
#[ignore = "needs the translation model"]
async fn every_line_gets_a_translation_of_its_own() {
    let env = |n: &str| PathBuf::from(std::env::var(n).unwrap_or_else(|_| panic!("set {n}")));
    let mut p = project_file::load(&env("SE_PROJECT"))
        .await
        .unwrap()
        .project;
    p.captions.truncate(30);
    let start = std::time::Instant::now();
    let stop = AtomicBool::new(false);
    let server = Server::start(
        &server_path(None).unwrap(),
        &translation_model(&env("SE_MODELS")),
        &ChildSlot::default(),
        &stop,
    )
    .await
    .unwrap();
    println!("started in {:.1} s", start.elapsed().as_secs_f32());
    let out = Mutex::new(vec![]);
    let to = if p.language == "en" { "no" } else { "en" };
    translate::translate(&server, &p, to, None, &[], &stop, |l| {
        out.lock().unwrap().extend(l)
    })
    .await
    .unwrap();
    println!("done in {:.1} s", start.elapsed().as_secs_f32());
    let out = out.into_inner().unwrap();
    for l in &out {
        println!("{}\n    {}", l.source, l.text);
    }
    let ids: Vec<&str> = p.captions.iter().map(|c| c.id.as_str()).collect();
    let got: Vec<&str> = out.iter().map(|l| l.caption_id.as_str()).collect();
    assert_eq!(got, ids);
    assert!(out.iter().all(|l| !l.text.trim().is_empty()));
}
