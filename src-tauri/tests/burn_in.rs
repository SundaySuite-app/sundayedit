//! Burn-in through the real ffmpeg, read back as pixels.
//!
//! What matters: the caption is in the picture when it should be, the preview shows the same as
//! the finished video, turned phone videos stay upright, and the original is left alone.
//!
//! Needs `ffmpeg`/`ffprobe` with libass (makes its own video):
//! `cargo test --test burn_in -- --ignored`

use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use sundayedit_lib::model::{Caption, ExportConfig, Project, Style, Word};
use sundayedit_lib::services::{burnin, video};

fn ffmpeg(args: &[&str]) -> Vec<u8> {
    let o = Command::new("ffmpeg")
        .args(["-v", "error", "-y"])
        .args(args)
        .output()
        .expect("ffmpeg");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    o.stdout
}

/// A blue video with a tone; `turn` is the rotation a phone would write.
fn make_video(path: &Path, seconds: u32, turn: Option<u32>) {
    let p = path.to_str().unwrap();
    let plain = path.with_extension("plain.mp4");
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        &format!("color=0x0000FF:s=1280x720:r=25:d={seconds}"),
        "-f",
        "lavfi",
        "-i",
        &format!("sine=d={seconds}"),
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        plain.to_str().unwrap(),
    ]);
    match turn {
        Some(t) => {
            let t = t.to_string();
            ffmpeg(&[
                "-display_rotation",
                &t,
                "-i",
                plain.to_str().unwrap(),
                "-c",
                "copy",
                p,
            ]);
        }
        None => std::fs::copy(&plain, path).map(|_| ()).unwrap(),
    }
}

fn project(path: &Path) -> Project {
    let m = video::probe(path).unwrap();
    let words = ["Kerygma", "betyr", "forkynnelse"];
    Project {
        id: "p".into(),
        name: "Test".into(),
        video_path: path.to_str().unwrap().into(),
        video_content_hash: String::new(),
        video_duration_ms: m.duration_ms,
        video_width: m.width,
        video_height: m.height,
        video_fps: m.fps,
        audio_wav_path: None,
        language: "no".into(),
        default_style: Style::default(),
        context_description: None,
        captions: vec![Caption {
            id: "c".into(),
            start_ms: 1000,
            end_ms: 2200,
            words: (0..3)
                .map(|i| Word::new(words[i], 1000 + 400 * i as i64, 1400 + 400 * i as i64, 90.0))
                .collect(),
            speaker_id: None,
            style_id: None,
            notes: None,
            ai_generated: true,
            last_edited_at: 0,
        }],
        speakers: vec![],
        export_config: ExportConfig::default(),
        questions: vec![],
        translations: vec![],
        word_list_id: None,
        created_at: 0,
        updated_at: 0,
    }
}

/// How much of the lower and upper third of the picture is not the blue background, 0..1.
fn text_share(rgb: &[u8], w: usize, h: usize) -> (f32, f32) {
    let share = |rows: std::ops::Range<usize>| {
        let px = &rgb[rows.start * w * 3..rows.end * w * 3];
        let n = px.as_chunks::<3>().0;
        n.iter().filter(|c| c[2] < 150 || c[0] > 100).count() as f32 / n.len() as f32
    };
    (share(h * 2 / 3..h), share(0..h / 3))
}

fn frame(video: &Path, at: &str, w: usize, h: usize) -> Vec<u8> {
    let scale = format!("scale={w}:{h}");
    let v = video.to_str().unwrap();
    // Seeking in a single picture finds nothing.
    let mut args = if at == "0" { vec![] } else { vec!["-ss", at] };
    args.extend(["-i", v, "-frames:v", "1", "-vf", &scale]);
    args.extend(["-pix_fmt", "rgb24", "-f", "rawvideo", "-"]);
    ffmpeg(&args)
}

#[test]
#[ignore = "needs ffmpeg with libass"]
fn the_caption_is_in_the_picture_and_the_preview_agrees() {
    let dir = tempfile::tempdir().unwrap();
    // Every character that means something to an ffmpeg filter.
    let folder = dir.path().join("Ola's [møte], del 1; 50%");
    std::fs::create_dir(&folder).unwrap();
    let source = folder.join("a.mp4");
    make_video(&source, 3, None);
    let before = std::fs::read(&source).unwrap();
    let mut p = project(&source);
    let mut seen = vec![];
    for look in Style::looks() {
        p.default_style = look;
        let out = folder.join("ut.mp4");
        let last = std::sync::Mutex::new(0.0f32);
        burnin::render(
            &p,
            &out,
            false,
            &|f| *last.lock().unwrap() = f,
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(*last.lock().unwrap() > 0.9, "progress reaches the end");
        let (with, top) = text_share(&frame(&out, "1.5", 640, 360), 640, 360);
        let (without, _) = text_share(&frame(&out, "0.4", 640, 360), 640, 360);
        assert!(
            with > 0.02 && without < 0.001 && top < 0.001,
            "{with} {without} {top}"
        );

        let jpeg = dir.path().join("s.jpg");
        std::fs::write(&jpeg, burnin::still(&p, 1500).unwrap()).unwrap();
        let (preview, _) = text_share(&frame(&jpeg, "0", 640, 360), 640, 360);
        assert!(
            (preview - with).abs() < 0.01,
            "preview {preview}, video {with}"
        );
        seen.push(with);
        let m = video::probe(&out).unwrap();
        assert!((m.duration_ms - p.video_duration_ms).abs() < 100 && m.audio_codec.is_some());
    }
    assert!(
        seen.windows(2).all(|w| (w[0] - w[1]).abs() > 0.002),
        "looks differ: {seen:?}"
    );
    assert_eq!(std::fs::read(&source).unwrap(), before);
}

#[test]
#[ignore = "needs ffmpeg with libass"]
fn a_turned_phone_video_stays_upright() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("a.mp4");
    make_video(&source, 3, Some(90));
    let mut p = project(&source);
    assert_eq!((p.video_width, p.video_height), (720, 1280));
    p.default_style.align_v = "top".into();
    let out = dir.path().join("ut.mp4");
    burnin::render(&p, &out, true, &|_| {}, &AtomicBool::new(false)).unwrap();
    let m = video::probe(&out).unwrap();
    assert_eq!((m.width, m.height), (720, 1280));
    let (bottom, top) = text_share(&frame(&out, "1.5", 360, 640), 360, 640);
    assert!(top > 0.02 && bottom < 0.001, "{top} {bottom}");
}

#[test]
#[ignore = "needs ffmpeg with libass"]
fn stopping_leaves_nothing_behind() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("a.mp4");
    make_video(&source, 20, None);
    let _ = std::fs::remove_file(dir.path().join("a.plain.mp4"));
    let stop = AtomicBool::new(false);
    let out = dir.path().join("ut.mp4");
    let r = burnin::render(
        &project(&source),
        &out,
        false,
        &|_| stop.store(true, Ordering::Relaxed),
        &stop,
    );
    assert_eq!(r.unwrap_err().code(), "cancelled");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}
