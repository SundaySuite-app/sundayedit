# SundayEdit

Captions that ask when they are unsure. SundayEdit listens to your recording on your own machine, writes the captions, and then asks you short questions about the words it does not trust. Mac and Windows, Norwegian and English.

> **Status:** 1.0.0-beta. A new app, rebuilt around one job. The video editor in 0.9 and earlier is gone; the tag `v0.9.0` still has it.

## How it works

1. **Add** one or more recordings. Say which language is spoken, and what it is about if you like.
2. **It listens twice.** Two different models hear the recording, one after the other. Where they disagree, one of them is wrong.
3. **It asks.** One short question at a time, with the sound: _Which word is this?_ _Who is speaking?_ Press 1–4, write it yourself, or skip. An answer goes for every place with the same doubt.
4. **Correct, style, translate, export.** SRT, VTT, ASS, Word, plain text, or a video with the captions in the picture.

## Promises

- **Nothing is uploaded.** The network is used to fetch models and updates, and for nothing else.
- **The AI never changes a word on its own.** It can only ask. There are two exceptions. A word you have confirmed in your own word list is written your way. And where the first model skipped a sentence that the second one heard, the sentence is put in and underlined with a dashed line, so you can take it out again with one click.
- **What you skipped stays visible.** A doubt nobody answered is still yellow in the text.
- **What you see is what you get.** The preview is made by the same engine as the finished video.

How well does it find its own mistakes? See [docs/CALIBRATION.md](docs/CALIBRATION.md), including what has not been measured yet.

## What it needs

- macOS 13.3 or newer, or Windows 10 or newer
- 2–8 GB of disk for the models, fetched the first time the app runs
- 16 GB of memory for translation
- On Intel Macs the app listens once instead of twice, does not tell voices apart, and does not translate: the libraries it needs are not made for them

## Development

Node 24, Rust 1.98 and cmake.

```bash
npm ci
npm run sidecars                             # ffmpeg, ffprobe and llama-server, by checksum
npm run tauri dev -- --features whisper      # without the feature the app cannot listen
npm run check                                # lint, types, unit tests, clippy, cargo test
npm run test:e2e                             # the whole interface, against a stand-in engine
```

Where things are: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Why they are so: [docs/DECISIONS.md](docs/DECISIONS.md). What to try by hand before a release: [docs/SMOKE-TEST.md](docs/SMOKE-TEST.md). How to release: [docs/DISTRIBUTION.md](docs/DISTRIBUTION.md).

## Licence

MIT, see [LICENSE](LICENSE). Bundled programs, fonts and models have their own: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
