# How good is it at finding its own mistakes?

Measured first on 31 December 2026, on eleven English conversations of four to seven minutes each: two people on a sofa, good microphones, many names. An M1 Pro. The program is `src-tauri/examples/bevis`; the recordings are private and not in the repository.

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

## More recordings, 2 January 2027

Nine more videos from the same kind of sofa conversation, none seen before and no rule changed: eight English (95 minutes, 16 697 words) and one Norwegian (13 minutes). Each had a word list of two to four names taken from its file name.

|                                                     | Eight English videos  | One Norwegian video |
| --------------------------------------------------- | --------------------- | ------------------- |
| Words that differ                                   | 2359 of 16 697 (14 %) | 731 of 1923 (38 %)  |
| Questions about a place that differs                | 77 of 111 (69 %)      | 14 of 15            |
| Differing places that are asked about or underlined | 501 of 1143 (44 %)    | 172 of 305 (56 %)   |

### Why the second number stays near 45 %

We counted where the two models disagree with each other. Those are the only places the app can see, apart from words a model is unsure of.

|                           | Places that differ from the captions | Of them, the two models also disagree |
| ------------------------- | ------------------------------------ | ------------------------------------- |
| Nine English videos, 2026 | 527                                  | 232 (44 %)                            |
| Eight English videos      | 1229                                 | 575 (47 %)                            |
| The Norwegian video       | 315                                  | 181 (57 %)                            |

(Counted with a plainer word comparison than the table above, so the totals are a little different.)

The app asks about or underlines nearly as many places as the models disagree on. The rest, about half, are places where both models wrote the same and the person who made the captions wrote something else: "jo", "og" and "and" taken out, "Brand Couch" written as one word, "funker" changed to "fungerer", and some letters misread when the captions were read out of the picture. A few are real mistakes that both models make alike. So **70 % cannot be reached against edited captions**, and this measure cannot say how many real mistakes go unmarked. Only an answer key corrected by ear can.

### Norwegian: the first model leaves sentences out

In the Norwegian video NB-Whisper wrote 1835 words where Pianissimo wrote 2440 and the finished captions have 1920. It does not only drop hesitations. In 36 places it left out five words or more that Pianissimo heard, 324 words in all, and the finished captions have about 300 words that NB-Whisper never wrote, such as a whole sentence introducing the guest. Pianissimo lacked about 40 of them. The gaps are spread through the recording and are not at the joins between the pieces of sound, so it is the model that shortens, not the way we cut.

It also wrote wrong words where Pianissimo was right ("Det merkelige datamaskinen" for "Merkevareplattformen"), and got the name Deichman wrong in four ways. With the name in the word list, the four spellings became the first four questions, each offering the right one.

English Whisper does the same more rarely: eight such gaps, 138 words, in a video of 23 minutes.

Where words are missing the place is marked, and the other model's words are offered. But this is the text the user starts from, and typing sentences back in is the slowest kind of correction. NB-Whisper is also published in a verbatim version (`NbAiLab/nb-whisper-large-verbatim`). We tried it on the same video. It keeps the sentences, but writes everything in small letters with no full stops, repeats every "en offentlig, en offentlig", and still gets "Merkevareplattformen" wrong. Counted as words to change before the text equals the finished captions (1920 words):

|                                                                    | Words written | Swap | Type in | Take out | In all |
| ------------------------------------------------------------------ | ------------- | ---- | ------- | -------- | ------ |
| NB-Whisper, as shipped                                             | 1829          | 178  | 328     | 237      | 743    |
| NB-Whisper verbatim                                                | 2536          | 188  | 45      | 661      | 894    |
| Pianissimo as the text                                             | 2440          | 159  | 42      | 562      | 763    |
| As shipped, with gaps of five words or more filled from Pianissimo | 2166          | 179  | 136     | 382      | 697    |

So the verbatim model is not the answer. Filling the long gaps from the other model is the only thing that lowered the total, and it more than halves what has to be typed in. The same on the seventeen English videos, with gaps of six words or more, changed little: 2428 words to change became 2339 in the eight new ones, and 902 became 905 in the nine earlier ones. This is worked out from the two transcripts, not built into the app, and rests on one Norwegian video.

Swapping the two Norwegian models, so that Pianissimo gives the text, did not help against these captions: as many words differ, and three times as many words get marked (29 % against 9 %).

## Not measured

- **Norwegian beyond one conversation.** One Bokmål video of 13 minutes is all that has been measured.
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
