//! Rotated sources: probe the DISPLAY frame, and let ffmpeg do the rotating.
//!
//! The defect: `parse_ffprobe_json` read `width`/`height` and nothing else. A
//! portrait phone clip is stored LANDSCAPE (1920x1080) with a display matrix
//! asking for a quarter turn, so we probed it as landscape, built a landscape
//! project canvas from it — and then ffmpeg auto-rotated the decoded frame to
//! 1080x1920 at export. Preview and canvas said one thing, the render did
//! another.
//!
//! Run (needs `ffmpeg`/`ffprobe` on PATH; generates its own fixtures):
//! ```sh
//! cargo test --manifest-path src-tauri/Cargo.toml \
//!   --test rotation_display_dimensions -- --ignored --nocapture
//! ```

use std::path::{Path, PathBuf};
use std::process::Command;

use sundayedit_lib::services::video::probe;

// ── fixtures ─────────────────────────────────────────────────────────────────

const SRC_W: i64 = 320;
const SRC_H: i64 = 120;

fn tmp(name: &str) -> PathBuf {
    std::env::temp_dir().join(name)
}

/// A LANDSCAPE 320x120 clip: red on the left half, green on the right.
/// After a quarter turn the two colours stack instead — which is exactly the
/// signal the pixel probes below read.
fn generate_split(dst: &Path) {
    let _ = std::fs::remove_file(dst);
    let st = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            &format!("color=c=red:s={}x{SRC_H}:r=25:d=2", SRC_W / 2),
            "-f",
            "lavfi",
            "-i",
            &format!("color=c=green:s={}x{SRC_H}:r=25:d=2", SRC_W / 2),
            "-filter_complex",
            "[0:v][1:v]hstack=inputs=2,format=yuv420p[v]",
            "-map",
            "[v]",
            "-c:v",
            "libx264",
            "-an",
        ])
        .arg(dst)
        .status()
        .expect("spawn ffmpeg (split fixture)");
    assert!(st.success(), "split fixture generation failed");
}

/// Stamp a rotation onto `src` without re-encoding: write the mov/mp4 display
/// matrix, the same thing an iPhone writes when it records with the phone held
/// upright.
///
/// `-display_rotation` (an INPUT option) rather than `-metadata:s:v rotate=N`.
/// The metadata spelling was deprecated in ffmpeg 7 and is silently DROPPED by
/// ffmpeg 8 — the fixture came out unrotated and the test measured nothing.
/// `-display_rotation` produces a byte-identical matrix on 6.0 and 8.1.
fn stamp_rotation(src: &Path, dst: &Path, degrees: i32) {
    let _ = std::fs::remove_file(dst);
    let st = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-display_rotation",
            &degrees.to_string(),
            "-i",
        ])
        .arg(src)
        .args(["-c", "copy"])
        .arg(dst)
        .status()
        .expect("spawn ffmpeg (rotation stamp)");
    assert!(st.success(), "could not stamp a {degrees}° display matrix");
    // A fixture that quietly lost its rotation would make every assertion
    // below pass for the wrong reason. Prove the matrix is there.
    let raw = Command::new("ffprobe")
        .args(["-v", "error", "-print_format", "json", "-show_streams"])
        .arg(dst)
        .output()
        .expect("spawn ffprobe");
    let json = String::from_utf8_lossy(&raw.stdout);
    assert!(
        json.contains("\"rotation\""),
        "the {degrees}° fixture carries no display matrix — the recipe that \
         writes one has changed under this ffmpeg build:\n{json}"
    );
}

// ── the tests ────────────────────────────────────────────────────────────────

/// A quarter turn swaps the reported frame. A half turn does not.
#[test]
#[ignore = "needs ffmpeg/ffprobe on PATH (generates its own fixtures)"]
fn probe_reports_the_display_frame_not_the_coded_one() {
    let land = tmp("sundayedit_rot_land.mp4");
    generate_split(&land);

    let flat = probe(&land).expect("probe the unrotated fixture");
    assert_eq!(
        (flat.width as i64, flat.height as i64),
        (SRC_W, SRC_H),
        "an unrotated clip must be reported exactly as stored"
    );

    for (deg, want) in [
        (90, (SRC_H, SRC_W)),
        (270, (SRC_H, SRC_W)),
        (180, (SRC_W, SRC_H)),
    ] {
        let rotated = tmp(&format!("sundayedit_rot_{deg}.mp4"));
        stamp_rotation(&land, &rotated, deg);

        // The container really does still store the landscape frame — if this
        // ever stops being true the test below is measuring nothing.
        let raw = Command::new("ffprobe")
            .args(["-v", "error", "-print_format", "json", "-show_streams"])
            .arg(&rotated)
            .output()
            .expect("spawn ffprobe");
        let json = String::from_utf8_lossy(&raw.stdout);
        assert!(
            json.contains(&format!("\"width\": {SRC_W}")),
            "rotate={deg}: the coded frame should still be {SRC_W} wide"
        );

        let m = probe(&rotated).expect("probe the rotated fixture");
        assert_eq!(
            (m.width as i64, m.height as i64),
            want,
            "rotate={deg}: probe must report the DISPLAY frame"
        );

        let _ = std::fs::remove_file(&rotated);
    }
    let _ = std::fs::remove_file(&land);
}
