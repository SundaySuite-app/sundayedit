# Changelog

All notable changes to SundayEdit are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
(This file starts at 0.5.1 — the first broadly published release; earlier
history lives in the git log and `docs/ARCHITECTURE.md`'s phase table.)

## [Unreleased]

## [1.0.0-beta.1] — not released

A new app around one job: captions that ask when they are unsure. See ADR-016 to ADR-020.

### Added

- Two local models hear every recording. Where they disagree, the app asks, one short question at a time, with the sound.
- Where the first model skipped a sentence the second one heard, the sentence is put in and underlined with a dashed line. One click takes it out again.
- Norwegian (NB-Whisper and Pianissimo) and English (Whisper turbo and Parakeet).
- Voices told apart on the machine, word lists that are remembered, and a queue that survives a restart.
- Translation on the machine, line by line.
- The preview is made by the same engine as the finished video.

### Changed

- macOS 13.3 or newer is required.
- The interface is Norwegian and English only.
- Older projects open as a copy with their captions and word list.

### Removed

- The video editor: timeline, clips, effects, reels and media library.
- Cloud transcription, cloud AI and stored API keys.
- Confidence tiers.

## [0.9.0] — 2026-09-19

Carries the unreleased work of 2026-08-29…31 (R3) plus the framework round of
2026-09-19.

### Added

- Per-clip gain and fade in/out, per-track faders and mix headroom; overlapping
  audio no longer sums into clipping (#60).
- Missing-media detection on project open, with relink that keeps every clip
  attached (#57).
- Highlight Reel panel, selectable export codec/encoder, clip duplicate
  (Cmd+D) and copy/paste (#61).
- The update banner shows the release note shipped with the version (#62).

### Fixed

- Undo covers the AI/dock panels and autosave; two export messages that
  misreported the result (#58).
- Portrait (rotated) sources get a portrait canvas; absurd VFR frame rates are
  clamped; fit-to-canvas, chained transitions and text rendering (#63).

### Changed

- ffmpeg 6.1.1 (`ffmpeg-static`) → 9.0.1 via SundayRec's pinned fetcher,
  universal macOS sidecars included (#81).
- reqwest 0.13 on the `ring` provider with OS root certificates, sha2 0.11,
  TypeScript 7, vitest 5, Node 22 in CI, Rust 1.98.1 (#76–#80).

## [0.8.0] — 2026-08-10

Everything under "Unreleased" below this heading in the previous revision is
now released as 0.8.0: the night hardening round (22 confirmed bug fixes,
thumbnails, split/delete, i18n ×7, render-efficiency pass) plus the whole
OSS-integration programme (E1–E6, E8).

### Added

- **Karaoke captions.** ASS `\k`/`\kf` timing generated from the per-word ASR
  timings we already had, driven by a single Rust source of truth
  (`services/karaoke.rs`) that the preview overlay mirrors, so what plays is
  what burns in. Off by default; a disabled karaoke block leaves the ASS
  output byte-identical.
- **GPU preview compositor (PixiJS), behind a flag, default off.** Two
  independent gates — a persisted user setting and a WebGL2 probe that
  rejects software contexts. With the flag off the preview renders exactly as
  it did before, pinned by a byte-for-byte markup test.
- **Curated clip effects** (brightness, contrast, saturation, grayscale) with
  one Rust and one TypeScript definition pinned against each other, and
  parity tests that render through the real ffmpeg builder and measure the
  output rather than comparing strings.
- Filmstrips on video clips, gap operations (detect/insert/remove/pack with
  protected gaps), and an anchored zoom that keeps the point under the
  pointer fixed.
- A real timeline clock (`PlaybackClock`, AudioContext-derived) that keeps
  time when the browser throttles animation frames.

### Changed

- macOS builds now declare a user agent containing a Safari token. PixiJS
  picks its texture-upload path by regex-matching the user agent, and Tauri's
  WKWebView string lacks that token, which cost 42× on frame upload
  (28.92 → 0.69 ms). The webview makes no external requests, so nothing else
  observes the string. See ADR-010.
- Releases can now be cut without Apple notarization (`workflow_dispatch`
  with `notarize` off), producing a signed but un-notarized macOS build.

### Known limitations

- The macOS build for this release is **signed but not notarized** — Apple's
  Program License Agreement is unsigned, and notarization returns HTTP 403
  until it is. On first launch, right-click the app → **Open**, or run
  `xattr -cr /Applications/SundayEdit.app`.
- `jassub` (exact libass preview) is deliberately **not** adopted: it is
  LGPL-2.1+/FTL, not MIT, and that is an owner decision. See
  `THIRD-PARTY-NOTICES.md`.

### Fixed

- Night bug-hunt: **22 adversarially confirmed findings fixed**, each with a
  regression test. Highlights:
  - Fresh import now backfills the NLE state (media item + video/caption
    tracks + one placed clip) — the media bin and lanes are no longer empty on
    first import; load-time backfill only fires for genuine v≤3 files
    (`tracks_persisted` marker), so a deliberately emptied timeline stays
    empty on reload.
  - Compose export honors `Track.enabled` / `muted` / `solo`; the simple-path
    export gained progress events + cancel (previously hung at 0 % and
    ignored cancel); odd source dimensions are evened up for libx264 yuv420p.
  - Transition picker offers only real ffmpeg `xfade` names; legacy kinds
    normalize and self-heal — proven by an integration test composing every
    picker option with real ffmpeg.
  - Timeline ops: trim clamps against neighbours without sliding content,
    slow-motion split keeps spans lossless (f64), overlapping add places into
    the gap; `timeline_end_ms` computed in f64 with TS-parity guarded.
  - Store/interaction: compare-and-swap project commits (no concurrent
    clobbering), latest-wins for in-flight op arrivals, latched
    "video unavailable" overlay resets on source change, drag pointercancel
    aborts cleanly, stale preview proxy invalidated on edit, drag-drop import
    listener race/leak fixed, shuttle keys ignore modifier combos.

### Added

- Deferred NLE UI surface: clip/media-bin **thumbnails** (per-media cache),
  **split at playhead** (B key + inspector button), **ripple-delete**
  (Delete), **remove track / remove media** with backend rejections surfaced
  in the UI.
- NLE i18n completed: the media-bin/track/inspector keys translated across all
  7 locales (sv/da/de/fr/pl were falling back to English).
- **Clip effects** — brightness, contrast, saturation and black & white, in the
  Clip Inspector, undoable like every other edit. The list is a _curated
  registry_: only effects the ffmpeg export can actually render are offerable,
  and the panel shows the exact filter each clip will export with. Colour is
  applied before geometry in the export chain (ADR-013).
- **GPU preview compositor (experimental, off by default)** — Settings →
  Preview turns on a PixiJS stage that finally shows a clip's transform and
  effects live in the preview instead of only at export. Requires WebGL2 and
  switches itself off, with an explanation, on machines that cannot run it;
  with the flag off the preview is unchanged.

### Changed

- Render-efficiency pass (measured): Timeline ruler/lane-headers/lanes are
  memoized subtrees — per playhead tick only the timecode, playhead line, and
  MediaPlayer reconcile; redundant caption-vec clones removed in Rust ops;
  `validate_timeline` guarded by a 5000-clip stress test.
- Dependencies: npm/cargo/actions minor-patch groups bumped; `quinn-proto`
  0.11.14 → 0.11.16 (RUSTSEC advisory); `zip` 2 → 4, `sqlx` 0.8 → 0.9,
  `ts-rs` 11 → 12; added `pixi.js` 8 (MIT, lazy-loaded — only fetched when the
  GPU preview flag is on).
- macOS builds now set a custom webview user agent that carries a `Safari`
  token. PixiJS detects WebKit by user agent to pick its GPU upload path, and
  without the token the preview compositor ran 42× slower per frame. macOS
  only; the webview makes no external network requests, so nothing else sees
  it. See `docs/DISTRIBUTION.md` and ADR-010's addendum.

- Seam-hardening round over the E1–E6 work (`docs/OSS-PROGRAM-REPORT.md`):
  - The **filmstrip now appears on its own.** Its paint list was memoized on
    inputs that never change when a tile finishes rendering, so the strip
    stayed blank until an unrelated scroll or edit happened to invalidate it.
  - While finer tiles render, the **coarse stand-in is drawn in the right
    place** and once — it was being squeezed into each child's slot and
    repeated per sibling, stacking its opacity into a bright band.
  - The GPU preview now **says when it is approximate** (a cropped clip, a
    stacked composite). The scene already computed this and nothing showed it,
    so the preview drew those frames silently wrong until export.
  - New executable mirror-parity guard: the Rust karaoke ladder, tile grid and
    effect registry are run over an adversarial table, frozen to a fixture, and
    replayed through the TypeScript mirrors — 199 assertions replacing three
    "keep these in lockstep" comments. No drift was found.

Gates: vitest 916 · cargo 792 (clippy `-D warnings`) · Playwright 58/58 ·
29 real-ffmpeg integration tests.

## [0.7.0] — 2026-07-15

### Added

- **Multi-track NLE** (ADR-007/008/009): four track kinds
  (Video/Audio/Caption/Overlay) — captions stay first-class and the
  confidence-highlighting pipeline is untouched. Media pool + media bin,
  timeline lanes with drag/trim/snap, clip inspector, transitions,
  transforms, speed; 15 pure-function timeline ops mirroring the caption-op
  contract.
- **Compose export**: the timeline is flattened by a pure-function-built
  ffmpeg `filter_complex` (per-item trim/transform/overlay, `xfade`
  transitions, `amix` audio, ASS caption layer last) with progress + cancel.
- **Preview**: real `<video>` bound to the playhead clock + canvas overlay,
  with a low-res preview-proxy render fallback.
- **Sermon highlight-reel studio**: batch clips per platform (#11), batch
  burn-in moved to a blocking thread (#12).
- **Universal macOS binary** — Intel + Apple Silicon in one DMG, with lipo'd
  ffmpeg/ffprobe sidecars (#13).
- Deep-link: canonical sunday-contracts `MediaHandoff` superset (#9).

### Fixed

- Local transcription: Metal GPU, UI-freeze, real progress, cancel (#10).

## [0.6.0] — 2026-06-13

> ⚠️ The `v0.6.0` tag exists but the release build **failed to publish** — no
> binaries shipped for this version. Everything below reached users with
> v0.7.0.

### Added

- Sunday Account: read the shared cross-app account session; `sunday-auth`
  via git tag so CI builds standalone (#5, #8).
- Deep-link: echo the recording path back in the captions hand-back (#6).

### Fixed

- Export audit (#2): comma field-injection, hex panic, retime overflow,
  silent save.
- Find & replace: zero-width/no-op edge cases + launch-time failure toasts (#3).
- Contiguous VTT cue numbering + dead filler entries dropped (#7).
- CI: mac notarization re-enabled via a fresh app-specific password (#4).

## [0.5.1] — 2026-06-09

Last published release before 0.7.0 (marked Latest).

### Added

- SundayEdit branding: official logo + icon, favicon/title, grouped dock-rail
  clusters, ⌘K command palette.

### Changed

- Version alignment + cleanup; dropped the "Verbatim" working title from
  remaining comments.
- CI: mac notarization temporarily disabled (stale app password) so the build
  could ship.

[Unreleased]: https://github.com/SundaySuite-app/sundayedit/compare/v0.9.0...HEAD
[1.0.0-beta.1]: https://github.com/SundaySuite-app/sundayedit/compare/v0.9.0...HEAD
[0.9.0]: https://github.com/SundaySuite-app/sundayedit/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/SundaySuite-app/sundayedit/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/SundaySuite-app/sundayedit/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/SundaySuite-app/sundayedit/compare/v0.5.1...v0.6.0
[0.5.1]: https://github.com/SundaySuite-app/sundayedit/compare/v0.5.0...v0.5.1
