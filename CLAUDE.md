# CLAUDE.md — SundayEdit

A desktop app that makes captions on the user's own machine and asks about the words it is unsure of. Mac and Windows. Norwegian and English.

It is a captioning tool and nothing else. Video editing, clips for social media, cloud services and more languages were deliberately left out (ADR-016).

## Rules that are never broken

1. **The AI never changes a word on its own.** Text changes only through an answer (`questions::answer`), the user's own edit, or a word-list term the user has _confirmed_. One more thing is allowed before the user has answered: a sentence the first listener skipped is put in from the second and marked (`doubt::gaps`, ADR-021). The first listener's own words are never changed or removed by it. Tests hold this in place.
2. **Nothing leaves the machine.** The network is used for models and updates only. No cloud transcription, no telemetry.
3. **What is exported matches the preview.** Both come from the same ffmpeg call (`services/burnin.rs`).
4. **Doubt is shown, never hidden.** A skipped question stays yellow in the text.
5. **Claims are measured.** No number about accuracy goes into the app, the site or the docs unless it is in `docs/CALIBRATION.md`, with how it was measured.
6. **Editing feels instant.** No waiting while the user corrects text.

## Stack

Tauri 2 (Rust, edition 2024), React 19, TypeScript, Tailwind 4, Zustand, TanStack Query. SQLite through sqlx. whisper.cpp for the first listener, ONNX Runtime for the second and for voices, `llama-server` as a separate process for translation, ffmpeg for sound and video.

## Where things are

`docs/ARCHITECTURE.md` has the map. In short: `src-tauri/src/services` is the engine, `src-tauri/src/commands` the thin layer over it, `src/lib` the state and helpers, `src/features` one folder per view.

- Types that cross the border are generated from Rust into `src/lib/bindings` by `cargo test`. Never edit them.
- Every command has one wrapper in `src/lib/ipc.ts`. `tests/ipc_command_parity.rs` fails if the two sides disagree.
- All text is in `src/lib/i18n.ts`, Norwegian and English side by side.

## The look

Colours mean something, and always the same thing: yellow = the AI is unsure and needs you, green = done, blue = the machine is working, red = wrong or about to be deleted, and each voice has its own. Never colour alone: a symbol, letter or word goes with it. Tokens are in `src/styles/tokens.css`.

## Working here

- `npm run check` before every commit. Listening code is behind the `whisper` feature: also run `cargo clippy --all-targets --features bevis -- -D warnings` and `cargo test --features whisper --lib` in `src-tauri` when you touch it.
- `npm run test:e2e` runs the interface against a stand-in engine (`tests/e2e/fixtures/backend.ts`). It does not prove that the engine works; `docs/SMOKE-TEST.md` does.
- Changing the doubt rules means measuring again (`docs/CALIBRATION.md`).
- Recordings used for testing are never committed.
