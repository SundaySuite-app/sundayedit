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

#### Libraries beside `llama-server` on Windows

The Windows release also holds DLLs, and the app ships the ones it finds there:

- `llama*.dll`, `ggml*.dll` and `mtmd.dll`: parts of llama.cpp and ggml, under the licence above.
- `libomp.dll`: the LLVM OpenMP runtime, Apache License 2.0 with LLVM Exceptions
  (<https://github.com/llvm/llvm-project/blob/llvmorg-22.1.8/openmp/LICENSE.TXT>). Its licence
  file, `LICENSE-LLVM-OpenMP`, lies next to it in the app.

### whisper.cpp

The first listener, built into the app from the source in the `whisper-rs-sys` crate
(whisper.cpp 1.8.3, with its copy of ggml). The Rust bindings, `whisper-rs`, are in the
public domain (Unlicense). <https://github.com/ggml-org/whisper.cpp>

```
MIT License

Copyright (c) 2023-2024 The ggml authors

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

### ONNX Runtime

Runs the second listener and tells voices apart. Version 1.31.0, linked into the app from the
prebuilt library the `ort-sys` crate fetches; not in the build for Intel Macs.
<https://github.com/microsoft/onnxruntime>, whose own third-party notices are in
<https://github.com/microsoft/onnxruntime/blob/v1.31.0/ThirdPartyNotices.txt>.

```
MIT License

Copyright (c) Microsoft Corporation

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
