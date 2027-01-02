# How good is it at finding its own mistakes?

Measured on 31 December 2026, on eleven English conversations of four to seven minutes each: two people on a sofa, good microphones, many names. An M1 Pro. The program is `src-tauri/examples/bevis`; the recordings are private and not in the repository.

## What was compared with what

The answer key is the captions a person had already made for the finished videos, read back out of the picture. **Those captions are edited for reading**: hesitations and repeated words are gone, and some sentences are tidied. So a "difference" below is a place where the app and that person wrote something else. Many are not mistakes by the app. The numbers say more about how it compares than about how many errors it makes.

## The numbers

The question rules were tuned on three other videos and then frozen. Six videos were used while choosing models. Five were not opened until everything was finished.

|                                                         | Six videos         | Five untouched videos |
| ------------------------------------------------------- | ------------------ | --------------------- |
| Words that differ, Whisper turbo                        | 589 of 5478 (11 %) | 842 of 7512 (11 %)    |
| **Questions about a place that differs**                | 39 of 55 (71 %)    | **32 of 52 (62 %)**   |
| **Differing places that are asked about or underlined** | 135 of 321 (42 %)  | **216 of 483 (45 %)** |
| Questions per recording                                 | 9                  | 10                    |

The aims were 60 % and 70 %. The first was reached. **The second was not.** More than half of the places that differ are neither asked about nor marked. Both models hear the same thing there, or the person edited the text. How much is which is not known.

A person also listened to nine short clips without seeing the answers. Of five places the app asked about, three were real mistakes. Of four places where both models agreed against the captions, two were right and two wrong. Nine is far too few to conclude from.

So: read the captions through before publishing. The questions shorten the work; they do not replace it.

## Not measured

- **Norwegian.** NB-Whisper and Pianissimo were chosen from what their makers publish. Nothing has been measured on our own recordings.
- Nynorsk, dialects, sermons, one voice in a large room, poor sound, songs.
- Translation. Three models were compared on a small sample and judged by reading.
- Whether voices are told apart correctly.
- Windows.

## Measuring again

Do this when the models, the doubt rules (`services/doubt`) or the threshold (`ASK_FROM` in `services/questions.rs`) change.

```bash
cd src-tauri
export BEVIS_MODELLER=<folder with the models>
B="cargo run --release --features bevis --example bevis --"
$B lytt <recording> <no|en> <folder> [wordlist.txt]     # listen, both models
$B rettark <folder> <name>                              # a page for correcting the answer key by ear
$B maal <folder> <answer key.txt> --ordliste <wordlist.txt>
```

An answer key corrected by ear is worth far more than finished captions. Keep some recordings untouched until the end.
