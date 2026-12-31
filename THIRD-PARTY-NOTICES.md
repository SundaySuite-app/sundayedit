# Third-Party Notices

What SundayEdit ships with or fetches, besides ordinary npm and cargo packages.

## In the app

### Atkinson Hyperlegible Next

The typeface of the interface and of the captions on screen. Copyright 2020-2024 The Atkinson Hyperlegible Next Project Authors (<https://github.com/googlefonts/atkinson-hyperlegible-next>). SIL Open Font License 1.1: <https://openfontlicense.org>.

### llama.cpp

`llama-server` and its libraries, unchanged from release b13841 of <https://github.com/ggml-org/llama.cpp>. The licence is also in the app, next to the program.

```
MIT License

Copyright (c) 2023-2026 The ggml authors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### ffmpeg / ffprobe

SundayEdit bundles `ffmpeg`/`ffprobe` as Tauri sidecar binaries (not vendored
source — pulled at build time via `scripts/fetch-ffmpeg.mjs`). Licensing
details, including the GPL/LGPL compliance note for public releases, are
already documented in `docs/DISTRIBUTION.md` (see "ffmpeg sidecar (wired)")
and are not duplicated here.

## Models, fetched by the app when the user asks for them

| Model                  | Used for                   | Maker               | Licence    |
| ---------------------- | -------------------------- | ------------------- | ---------- |
| NB-Whisper Large       | Norwegian, first listener  | Nasjonalbiblioteket | Apache 2.0 |
| Pianissimo             | Norwegian, second listener | Klang AI            | CC BY 4.0  |
| Whisper large-v3-turbo | English, first listener    | OpenAI              | MIT        |
| Parakeet TDT 0.6B v3   | English, second listener   | NVIDIA              | CC BY 4.0  |
| Segmentation 3.0       | Telling voices apart       | pyannote            | MIT        |
| CAM++                  | Telling voices apart       | 3D-Speaker          | Apache 2.0 |
| Gemma 4 E4B            | Translation                | Google              | Apache 2.0 |

Some are converted or quantised versions. Exactly which files, from where, is in `src-tauri/src/services/asr/packs.rs`. The app shows the makers under _Settings_.
