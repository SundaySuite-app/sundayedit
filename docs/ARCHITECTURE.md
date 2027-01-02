# Architecture

```
recording ─ ffmpeg ─► sound ─► first listener ─► second listener ─► voices ─► doubt ─► questions
                                                                                          │
       SRT VTT ASS DOCX TXT MP4 ◄─ export ◄─ style ◄─ translation ◄─ correct ◄─ answers ◄─┘
```

## The engine — `src-tauri/src`

| Where                              | What                                                                                                                                                             |
| ---------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `services/library.rs`              | The app's own database: recordings, word lists, settings. Projects are separate files beside it.                                                                 |
| `services/queue.rs`                | One recording at a time. Survives a restart, keeps the machine awake, stands aside for translation.                                                              |
| `services/pipeline.rs`             | One recording from sound to questions. Each piece is saved as it is done, so a run that is cut off goes on from there. Checks the language after about a minute. |
| `services/asr/first.rs`            | Whisper, one quiet-to-quiet piece at a time. Long recordings in one go made it skip speech.                                                                      |
| `services/asr/second.rs`           | Pianissimo (Norwegian) or Parakeet (English) through ONNX Runtime, leaning towards the word list.                                                                |
| `services/asr/captionize.rs`       | Words to captions: weighs every way of cutting the text at once.                                                                                                 |
| `services/asr/packs.rs`            | The models as packs the user understands, each file pinned to one revision, size and checksum.                                                                   |
| `services/voices.rs`, `diarize.rs` | Who speaks when, and which voice each line belongs to.                                                                                                           |
| `services/doubt/`                  | Pure functions: compare the two listeners, fill what the first one skipped, find places in doubt, score them, group the ones that repeat.                        |
| `services/questions.rs`            | Doubt to questions, and `answer`, the only way a suggestion can change a word that is in the text.                                                               |
| `services/wordlists.rs`            | Terms the user has confirmed, and suggestions waiting to be.                                                                                                     |
| `services/llm.rs`, `translate.rs`  | `llama-server` on 127.0.0.1, random port, a key for this one run, answers bound to a JSON schema. Each translation is tied to its own line.                      |
| `services/export.rs`, `burnin.rs`  | Files, and the picture with captions. The preview is one frame from the same filter as the video.                                                                |
| `services/project_file.rs`         | `.sundayedit` files: SQLite, schema 6. Older files are read, never written to: they are opened as a copy, and clips and timeline do not follow.                  |
| `services/operations.rs`           | Pure edits: a project in, a new project out.                                                                                                                     |
| `commands/`                        | What the interface can call. No logic.                                                                                                                           |

`build.rs` sets the cfg `onnx` where ONNX Runtime exists, that is everywhere but Intel Macs. Without the `whisper` feature the app builds and starts, but refuses to listen.

## The interface — `src`

| Where                    | What                                                                                           |
| ------------------------ | ---------------------------------------------------------------------------------------------- |
| `lib/app.ts`             | Where the user is, the queue, downloads, exports, settings.                                    |
| `lib/useProjectStore.ts` | The open project. Changes go one at a time through `change`, with undo and saving.             |
| `lib/ipc.ts`             | One typed wrapper per command.                                                                 |
| `lib/i18n.ts`            | All text.                                                                                      |
| `lib/player.ts`          | The one video or sound that plays.                                                             |
| `components/`            | Buttons, icons, the picture, the sound wave.                                                   |
| `features/`              | `queue`, `questions`, `fix`, `style`, `translate`, `export`, `wordlists`, `models`, `settings` |

There is no router. The view is a value in `useApp`.

The page plays the video itself when it can. When it cannot, the engine sends stills and the sound.

## Where the user's things are

In the app's data folder (`~/Library/Application Support/app.sundayedit` on a Mac): `models/`, the database, one project file per recording, and a work folder per recording. Recordings themselves stay where the user keeps them.
