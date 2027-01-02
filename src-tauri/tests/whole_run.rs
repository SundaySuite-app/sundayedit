//! The whole engine on a real recording: queue, both listeners, voices, questions.
//!
//! Needs the models and a recording, so it only runs when asked to:
//! `SE_MODELS=… SE_RECORDING=… SE_LANGUAGE=en cargo test --release --features whisper
//!  --test whole_run -- --ignored --nocapture`
#![cfg(feature = "whisper")]

use std::path::PathBuf;
use std::time::{Duration, Instant};

use sundayedit_lib::model::QuestionKind;
use sundayedit_lib::services::library::{
    Library, Recording, RecordingSettings, RecordingState, Step,
};
use sundayedit_lib::services::queue::{Queue, QueueEvent};
use sundayedit_lib::services::video;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs models and a recording"]
async fn from_recording_to_questions_with_a_pause_on_the_way() {
    // Shows why a recording failed; the user only gets a code.
    tracing_subscriber::fmt()
        .with_env_filter("warn,ort=error")
        .init();
    let env = |n: &str| std::env::var(n).unwrap_or_else(|_| panic!("set {n}"));
    let source = env("SE_RECORDING");
    let dir = tempfile::tempdir().unwrap();
    let library = Library::open(dir.path()).await.unwrap();
    let meta = video::probe(source.as_ref()).unwrap();
    let r = Recording {
        id: "r".into(),
        name: "Real".into(),
        source_path: source,
        has_video: true,
        duration_ms: meta.duration_ms,
        settings: RecordingSettings {
            language: env("SE_LANGUAGE"),
            word_list_id: None,
            topic: std::env::var("SE_TOPIC").unwrap_or_default(),
            split_speakers: true,
            return_to: None,
        },
        state: RecordingState::Waiting,
        step: Step::Prepare,
        progress: 0.0,
        open_questions: 0,
        exported: vec![],
        error: None,
        error_detail: None,
        created_at: 1,
    };
    library.put(&r).await.unwrap();
    let start = Instant::now();
    let queue = Queue::new(
        library,
        PathBuf::from(env("SE_MODELS")),
        Box::new(move |e| {
            if let QueueEvent::Recording(r) = e {
                println!(
                    "{:6.1} s {:?} {:?} {:.2}",
                    start.elapsed().as_secs_f32(),
                    r.state,
                    r.step,
                    r.progress
                );
            }
        }),
    );
    let worker = tokio::spawn(queue.clone().work());
    // Pause during the first listening, then go on.
    loop {
        let r = queue.library.recording("r").await.unwrap();
        if r.step == Step::First && r.progress > 0.0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    queue.pause("r").await.unwrap();
    queue.resume("r").await.unwrap();
    let r = loop {
        let r = queue.library.recording("r").await.unwrap();
        if matches!(r.state, RecordingState::Ready | RecordingState::Failed) {
            break r;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    };
    worker.abort();
    println!("{r:#?}");
    if let Ok(expected) = std::env::var("SE_EXPECT_ERROR") {
        assert_eq!(r.error.as_deref(), Some(expected.as_str()));
        return;
    }
    assert_eq!(r.state, RecordingState::Ready);
    let p = queue.library.project("r").await.unwrap();
    p.validate().unwrap();
    println!(
        "{} captions, {} speakers",
        p.captions.len(),
        p.speakers.len()
    );
    let filled = p
        .questions
        .iter()
        .filter(|q| q.kind == QuestionKind::Filled);
    println!(
        "{} places filled in from the second listener",
        filled.count()
    );
    for q in p.questions.iter().filter(|q| q.asked) {
        let o: Vec<&str> = q.options.iter().map(|o| o.text.as_str()).collect();
        println!("{:.2} {:?} «{}» {o:?}", q.score, q.kind, q.text);
    }
    if let Ok(out) = std::env::var("SE_SAVE") {
        std::fs::copy(dir.path().join("projects/r.sundayedit"), out).unwrap();
    }
    assert!(r.open_questions > 0);
}
