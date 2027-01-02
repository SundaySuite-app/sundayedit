# What to try by hand before a release

The automatic tests use a stand-in engine or no models. These runs need the real app, real models and a real recording. Use a build made with `npm run tauri build -- --features whisper`.

Tried so far on one machine only: Apple Silicon, macOS 27. "Trial build" means the release program without the app bundle around it. "Bundled app" is the packed app with its own ffmpeg and llama-server, ad hoc signed, and all network but localhost blocked.

| #   | Do this                                                         | It should                                                                               | Last tried                                                                                             |
| --- | --------------------------------------------------------------- | --------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------ |
| 1   | Fresh machine: install, open, fetch the models for one language | Download, check and unpack; go on after a break in the network                          | Not tried                                                                                              |
| 2   | Drop in an English video, network off, and let it finish        | Reach questions without the network                                                     | 2026-12-31, bundled app: 48 minutes ready in under 8 on an M1 Pro                                      |
| 3   | The same with a Norwegian recording                             | The same                                                                                | 2027-01-02, engine only: a real Bokmål conversation of 13 minutes. Nynorsk only with a synthetic voice |
| 4   | Pause, continue, quit in the middle, open again                 | Go on from where it was                                                                 | 2026-12-31, bundled app: killed at 68 %, went on from there, then two more in the queue                |
| 5   | Answer by keyboard, skip one, write one yourself, undo          | Change exactly those places; the skipped one stays yellow                               | 2026-12-31, trial build                                                                                |
| 6   | Translate                                                       | One line for each line; no `llama-server` left running afterwards                       | 2026-12-31, bundled app                                                                                |
| 7   | Export every format and a video with captions                   | The original is untouched; a frame of the video matches the preview                     | 2026-12-31, bundled app: 48 minutes of video in 6 minutes                                              |
| 8   | Open a project from 0.9                                         | Open as a copy, say that clips do not follow, leave the old file byte for byte the same | 2026-12-31, bundled app, with a file made by the 0.9.0 code                                            |
| 9   | `open "sundayedit://import?path=…"` with the app installed      | Open _Add recordings_ filled in                                                         | Not tried                                                                                              |
| 10  | Windows: all of the above                                       | The same, with no black windows flashing                                                | Not tried                                                                                              |
| 11  | Intel Mac                                                       | Listen once, no voices, no _Translate_                                                  | Not tried                                                                                              |
| 12  | Install the version before, publish this one, open the app      | Offer the update and restart into it                                                    | Not tried                                                                                              |

Engine only, with models on disk:

```bash
cd src-tauri
SE_MODELS=<models> SE_RECORDING=<file> SE_LANGUAGE=en cargo test --release --features whisper --test whole_run -- --ignored --nocapture
SE_MODELS=<models> SE_PROJECT=<file> cargo test --release --test translate_run -- --ignored --nocapture
```
