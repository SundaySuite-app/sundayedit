//! The models, as packs the user understands: Norwegian, English, speakers, translation.
//!
//! Every file is pinned to one revision, one size and one checksum — exactly the files that
//! were measured. A download goes to a `.part` file and only gets its real name once the
//! checksum matches, so a half or altered file can never be used.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::services::cancelled;

/// A download that gets no data for this long has failed. Not a limit on the total time.
const IDLE_TIMEOUT: Duration = Duration::from_secs(60);

const MISMATCH: &str = "the downloaded model does not match its checksum";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, export_to = "../../src/lib/bindings/ModelPack.ts")]
pub enum ModelPack {
    Norwegian,
    English,
    Speakers,
    Translation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/ModelPackInfo.ts")]
pub struct ModelPackInfo {
    pub pack: ModelPack,
    /// What the user has to download, in bytes.
    #[ts(type = "number")]
    pub download_bytes: u64,
    pub installed: bool,
    /// The models inside, with maker and licence — shown under «Om».
    pub credits: Vec<ModelCredit>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/ModelCredit.ts")]
pub struct ModelCredit {
    pub name: String,
    pub maker: String,
    pub license: String,
}

/// Streamed to the UI while a pack downloads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/PackProgress.ts")]
pub struct PackProgress {
    pub pack: ModelPack,
    #[ts(type = "number")]
    pub done_bytes: u64,
    #[ts(type = "number")]
    pub total_bytes: u64,
}

struct Source {
    url: &'static str,
    bytes: u64,
    sha256: &'static str,
    target: Target,
}

enum Target {
    /// Saved as it is, at this path under the models folder.
    File(&'static str),
    /// A .tar.bz2: each listed file is unpacked into the folder.
    Archive(&'static str, &'static [Packed]),
}

struct Packed {
    name: &'static str,
    bytes: u64,
    sha256: &'static str,
}

macro_rules! hf {
    ($repo:literal, $rev:literal, $file:literal) => {
        concat!(
            "https://huggingface.co/",
            $repo,
            "/resolve/",
            $rev,
            "/",
            $file
        )
    };
}

/// Turns sound into the features both second listeners read.
const MEL: Source = Source {
    url: hf!(
        "KlangAI/pianissimo-no-onnx",
        "787efb7be7493f05df20fa8693772d68ce1f3304",
        "nemo128.onnx"
    ),
    bytes: 138_824,
    sha256: "5b4a84c52eeaa615dc46d781cc7e4598f9b432184831d57493c48adcd01371a9",
    target: Target::File("pianissimo/nemo128.onnx"),
};

const NORWEGIAN: &[Source] = &[
    Source {
        url: hf!(
            "NbAiLab/nb-whisper-large",
            "8c6249fdeeb4dcd05e5735a4c39640607eb6e4ac",
            "ggml-model-q5_0.bin"
        ),
        bytes: 1_081_140_203,
        sha256: "feb5951ae694a62cfeb81fb501f6cfa8cc50d96bcddb1e4e8215f7006bac23a2",
        target: Target::File("nb-whisper-large-q5_0.bin"),
    },
    Source {
        url: hf!(
            "KlangAI/pianissimo-no-onnx",
            "787efb7be7493f05df20fa8693772d68ce1f3304",
            "encoder-model.int8.onnx"
        ),
        bytes: 648_153_975,
        sha256: "dda868690225e5348ac1c2cc31957959afe1970119bd6542559f6845a111309a",
        target: Target::File("pianissimo/encoder-model.int8.onnx"),
    },
    Source {
        url: hf!(
            "KlangAI/pianissimo-no-onnx",
            "787efb7be7493f05df20fa8693772d68ce1f3304",
            "decoder_joint-model.int8.onnx"
        ),
        bytes: 53_639_765,
        sha256: "073abf9dfd0ce7b6599dd601d42282b2f080da10afae634f2c7989b153295314",
        target: Target::File("pianissimo/decoder_joint-model.int8.onnx"),
    },
    Source {
        url: hf!(
            "KlangAI/pianissimo-no-onnx",
            "787efb7be7493f05df20fa8693772d68ce1f3304",
            "tokenizer.model"
        ),
        bytes: 360_916,
        sha256: "eacec2b0a77f336d4a2ca4a25a7047575d3c2b74de47e997f4c205126ed3135e",
        target: Target::File("pianissimo/tokenizer.model"),
    },
    Source {
        url: hf!(
            "KlangAI/pianissimo-no-onnx",
            "787efb7be7493f05df20fa8693772d68ce1f3304",
            "vocab.txt"
        ),
        bytes: 93_939,
        sha256: "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d",
        target: Target::File("pianissimo/vocab.txt"),
    },
    Source {
        url: hf!(
            "KlangAI/pianissimo-no-onnx",
            "787efb7be7493f05df20fa8693772d68ce1f3304",
            "prompt.onnx"
        ),
        bytes: 17_839_475,
        sha256: "fecaff2a6e3a95e2f7c441263062f7f04d33ea80bdcee308f7e93c4c4dbc2879",
        target: Target::File("pianissimo/prompt.onnx"),
    },
    MEL,
];

const ENGLISH: &[Source] = &[
    Source {
        url: hf!(
            "ggerganov/whisper.cpp",
            "5359861c739e955e79d9a303bcbc70fb988958b1",
            "ggml-large-v3-turbo.bin"
        ),
        bytes: 1_624_555_275,
        sha256: "1fc70f774d38eb169993ac391eea357ef47c88757ef72ee5943879b7e8e2bc69",
        // Same name as before 1.0, so nobody downloads it twice.
        target: Target::File("ggml-large-v3-turbo.bin"),
    },
    Source {
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2",
        bytes: 488_140_948,
        sha256: "45894326b0394a80b928be7f80dad937e94275acd0ebbd8de356c95f4d539f9d",
        target: Target::Archive(
            "parakeet",
            &[
                Packed {
                    name: "decoder.int8.onnx",
                    bytes: 11_845_274,
                    sha256: "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5",
                },
                Packed {
                    name: "encoder.int8.onnx",
                    bytes: 42_455_691,
                    sha256: "d3b34b1c10a55f1346d8d7d9ab20e162ecda65dc128c3eb46cc80580d5e126ec",
                },
                Packed {
                    name: "encoder.int8.weights",
                    bytes: 610_897_920,
                    sha256: "20ae5418d9d0a91e0ebe711d1c308dc01b63995aa7e46da42ab2b4e53106e98f",
                },
                Packed {
                    name: "joiner.int8.onnx",
                    bytes: 6_355_277,
                    sha256: "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98",
                },
                Packed {
                    name: "tokens.txt",
                    bytes: 93_939,
                    sha256: "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d",
                },
            ],
        ),
    },
    MEL,
];

const SPEAKERS: &[Source] = &[
    Source {
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-segmentation-models/sherpa-onnx-pyannote-segmentation-3-0.tar.bz2",
        bytes: 6_958_444,
        sha256: "24615ee884c897d9d2ba09bb4d30da6bb1b15e685065962db5b02e76e4996488",
        target: Target::Archive(
            "speakers",
            &[Packed {
                name: "model.onnx",
                bytes: 5_992_913,
                sha256: "220ad67ca923bef2fa91f2390c786097bf305bceb5e261d4af67b38e938e1079",
            }],
        ),
    },
    Source {
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx",
        bytes: 28_281_165,
        sha256: "53cab20ba8f2eb2f6e2d89ecc18e88ef3222169b61b4419cbc13666744a4574b",
        target: Target::File("speakers/voice.onnx"),
    },
];

const TRANSLATION: &[Source] = &[Source {
    url: hf!(
        "unsloth/gemma-4-E4B-it-GGUF",
        "bfc15c382204943c3a8fff0c750b94ae2364d7a3",
        "gemma-4-E4B-it-Q4_K_M.gguf"
    ),
    bytes: 4_977_171_584,
    sha256: "85a896a047553e842f25297ee5b031d64ff30147d9c4af17b1e4b394cd1fab87",
    target: Target::File("gemma-4-E4B-it-Q4_K_M.gguf"),
}];

impl ModelPack {
    pub const ALL: [ModelPack; 4] = [
        Self::Norwegian,
        Self::English,
        Self::Speakers,
        Self::Translation,
    ];

    /// The pack that listens to `language` ("no" or "en").
    pub fn for_language(language: &str) -> Self {
        if language == "en" {
            Self::English
        } else {
            Self::Norwegian
        }
    }

    fn sources(self) -> &'static [Source] {
        match self {
            Self::Norwegian => NORWEGIAN,
            Self::English => ENGLISH,
            Self::Speakers => SPEAKERS,
            Self::Translation => TRANSLATION,
        }
    }

    /// Every file of the pack, relative to the models folder.
    fn files(self) -> impl Iterator<Item = PathBuf> {
        self.sources().iter().flat_map(|s| match s.target {
            Target::File(p) => vec![PathBuf::from(p)],
            Target::Archive(dir, files) => {
                files.iter().map(|f| Path::new(dir).join(f.name)).collect()
            }
        })
    }

    pub fn is_installed(self, models: &Path) -> bool {
        self.sources().iter().all(|s| s.is_installed(models))
    }

    pub fn info(self, models: &Path) -> ModelPackInfo {
        let credit = |name: &str, maker: &str, license: &str| ModelCredit {
            name: name.into(),
            maker: maker.into(),
            license: license.into(),
        };
        ModelPackInfo {
            pack: self,
            download_bytes: self.sources().iter().map(|s| s.bytes).sum(),
            installed: self.is_installed(models),
            credits: match self {
                Self::Norwegian => vec![
                    credit("NB-Whisper Large", "Nasjonalbiblioteket", "Apache 2.0"),
                    credit("Pianissimo", "Klang AI", "CC BY 4.0"),
                ],
                Self::English => vec![
                    credit("Whisper large-v3-turbo", "OpenAI", "MIT"),
                    credit("Parakeet TDT 0.6B v3", "NVIDIA", "CC BY 4.0"),
                ],
                Self::Speakers => vec![
                    credit("Segmentation 3.0", "pyannote", "MIT"),
                    credit("CAM++", "3D-Speaker", "Apache 2.0"),
                ],
                Self::Translation => vec![credit("Gemma 4 E4B", "Google", "Apache 2.0")],
            },
        }
    }
}

fn has_size(p: &Path, bytes: u64) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() == bytes)
}

impl Source {
    fn is_installed(&self, models: &Path) -> bool {
        match self.target {
            Target::File(p) => has_size(&models.join(p), self.bytes),
            Target::Archive(dir, files) => files
                .iter()
                .all(|f| has_size(&models.join(dir).join(f.name), f.bytes)),
        }
    }
}

/// Delete the files of `pack`, except those another installed pack also needs.
pub fn delete(pack: ModelPack, models: &Path) -> AppResult<()> {
    let needed: Vec<PathBuf> = ModelPack::ALL
        .into_iter()
        .filter(|p| *p != pack && p.is_installed(models))
        .flat_map(|p| p.files())
        .collect();
    for f in pack.files().filter(|f| !needed.contains(f)) {
        match std::fs::remove_file(models.join(f)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    Ok(())
}

// ── Where each model lives ──────────────────────────────────────────────────

pub fn whisper_model(models: &Path, language: &str) -> PathBuf {
    models.join(if language == "en" {
        "ggml-large-v3-turbo.bin"
    } else {
        "nb-whisper-large-q5_0.bin"
    })
}
pub fn pianissimo_dir(models: &Path) -> PathBuf {
    models.join("pianissimo")
}
pub fn parakeet_dir(models: &Path) -> PathBuf {
    models.join("parakeet")
}
pub fn mel_model(models: &Path) -> PathBuf {
    models.join("pianissimo/nemo128.onnx")
}
pub fn segmentation_model(models: &Path) -> PathBuf {
    models.join("speakers/model.onnx")
}
pub fn translation_model(models: &Path) -> PathBuf {
    models.join("gemma-4-E4B-it-Q4_K_M.gguf")
}
pub fn voice_model(models: &Path) -> PathBuf {
    models.join("speakers/voice.onnx")
}

// ── Download ────────────────────────────────────────────────────────────────

fn part_path(p: &Path) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

/// Fetch whatever is missing from `pack`. Files already in place are not fetched again.
pub async fn download(
    pack: ModelPack,
    models: &Path,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(PackProgress),
) -> AppResult<()> {
    let total: u64 = pack.sources().iter().map(|s| s.bytes).sum();
    let mut before = 0;
    let mut report = |done| {
        on_progress(PackProgress {
            pack,
            done_bytes: done,
            total_bytes: total,
        })
    };
    for s in pack.sources() {
        if !s.is_installed(models) {
            fetch(s, models, cancel, |n| report(before + n)).await?;
        }
        before += s.bytes;
        report(before);
    }
    Ok(())
}

async fn fetch(
    s: &Source,
    models: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64),
) -> AppResult<()> {
    let target = match s.target {
        Target::File(p) => models.join(p),
        Target::Archive(dir, _) => models.join(format!("{dir}.tar.bz2")),
    };
    std::fs::create_dir_all(target.parent().unwrap_or(models))?;
    let part = part_path(&target);
    let client = crate::services::http::download_client(IDLE_TIMEOUT).map_err(net)?;
    fetch_to(&client, s, &part, cancel, &mut progress).await?;
    match s.target {
        Target::File(_) => std::fs::rename(&part, &target)?,
        Target::Archive(dir, files) => {
            let dir = models.join(dir);
            let archive = part.clone();
            let unpacked = tokio::task::spawn_blocking(move || unpack(&archive, &dir, files))
                .await
                .map_err(|e| AppError::Internal(format!("unpack: {e}")))?;
            let _ = std::fs::remove_file(&part);
            unpacked?;
        }
    }
    Ok(())
}

fn net(e: reqwest::Error) -> AppError {
    AppError::Network(e.to_string())
}

/// Fetch `s` into `part` and check it. A transfer that is cut off or cancelled leaves what
/// has come, to go on from next time; anything else removes it.
async fn fetch_to(
    client: &reqwest::Client,
    s: &Source,
    part: &Path,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(u64),
) -> AppResult<()> {
    let result = transfer(client, s, part, cancel, progress)
        .await
        .and_then(|got| check(&got, s.sha256));
    let keep = match &result {
        Err(AppError::Cancelled) => true,
        // A mismatch counts as a network error, but those bytes are no good.
        Err(AppError::Network(m)) => m != MISMATCH,
        _ => false,
    };
    if result.is_err() && !keep {
        let _ = std::fs::remove_file(part);
    }
    result
}

/// What is already in `part`: how much, and the checksum so far.
fn already(part: &Path, cancel: &AtomicBool) -> AppResult<(u64, Sha256)> {
    let mut hash = Sha256::new();
    let mut n = 0;
    let mut file = match std::fs::File::open(part) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((0, hash)),
        Err(e) => return Err(e.into()),
    };
    let mut buf = vec![0u8; 1 << 20];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled);
        }
        let read = file.read(&mut buf)?;
        if read == 0 {
            return Ok((n, hash));
        }
        hash.update(&buf[..read]);
        n += read as u64;
    }
}

/// Ask for `url` from byte `from`. Gives up as soon as `cancel` is set.
async fn request(
    client: &reqwest::Client,
    url: &str,
    from: u64,
    cancel: &AtomicBool,
) -> AppResult<reqwest::Response> {
    let mut get = client.get(url);
    if from > 0 {
        get = get.header(reqwest::header::RANGE, format!("bytes={from}-"));
    }
    tokio::select! {
        r = get.send() => r.map_err(net),
        () = cancelled(cancel) => Err(AppError::Cancelled),
    }
}

/// True if the answer is the rest of the file from byte `from`.
fn continues(resp: &reqwest::Response, from: u64) -> bool {
    resp.status() == reqwest::StatusCode::PARTIAL_CONTENT
        && resp
            .headers()
            .get(reqwest::header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.starts_with(&format!("bytes {from}-")))
}

/// Get the bytes that are missing and return the checksum of the whole file.
async fn transfer(
    client: &reqwest::Client,
    s: &Source,
    part: &Path,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(u64),
) -> AppResult<String> {
    let (mut n, mut hash) = tokio::task::block_in_place(|| already(part, cancel))?;
    if n == s.bytes {
        return Ok(hex(&hash.finalize()));
    }
    if n > s.bytes {
        (n, hash) = (0, Sha256::new());
    }
    let mut resp = request(client, s.url, n, cancel).await?;
    // A server that will not go on from there: take the whole file.
    if n > 0 && !continues(&resp, n) {
        if resp.status() != reqwest::StatusCode::OK {
            resp = request(client, s.url, 0, cancel).await?;
        }
        (n, hash) = (0, Sha256::new());
    }
    let mut resp = resp.error_for_status().map_err(net)?;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(n == 0)
        .open(part)?;
    file.seek(SeekFrom::Start(n))?;
    progress(n);
    loop {
        let chunk = tokio::select! {
            c = resp.chunk() => c.map_err(net)?,
            () = cancelled(cancel) => return Err(AppError::Cancelled),
        };
        let Some(bytes) = chunk else { break };
        n += bytes.len() as u64;
        if n > s.bytes {
            break; // Not the file we pinned; the checksum says so.
        }
        file.write_all(&bytes)?;
        hash.update(&bytes);
        progress(n);
    }
    file.sync_all()?;
    if n < s.bytes {
        return Err(AppError::Network("the download stopped short".into()));
    }
    Ok(hex(&hash.finalize()))
}

/// Unpack exactly the `wanted` files from a .tar.bz2 into `dir`, whatever folder they lie in
/// inside the archive. Nothing else is written, so an archive can't place files elsewhere.
fn unpack(archive: &Path, dir: &Path, wanted: &[Packed]) -> AppResult<()> {
    std::fs::create_dir_all(dir)?;
    let file = std::io::BufReader::new(std::fs::File::open(archive)?);
    let mut tar = tar::Archive::new(bzip2::read::BzDecoder::new(file));
    let mut found = 0;
    for entry in tar.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.into_owned();
        let Some(w) = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| wanted.iter().find(|w| w.name == n))
        else {
            continue;
        };
        let part = part_path(&dir.join(w.name));
        let mut out = std::fs::File::create(&part)?;
        let mut hash = Sha256::new();
        let mut buf = vec![0u8; 1 << 20];
        loop {
            let n = entry.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
            out.write_all(&buf[..n])?;
        }
        out.sync_all()?;
        if let Err(e) = check(&hex(&hash.finalize()), w.sha256) {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
        std::fs::rename(&part, dir.join(w.name))?;
        found += 1;
    }
    if found < wanted.len() {
        return Err(AppError::Network(
            "the model archive is missing files".into(),
        ));
    }
    Ok(())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn check(got: &str, want: &str) -> AppResult<()> {
    if got == want {
        Ok(())
    } else {
        Err(AppError::Network(MISMATCH.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deleting_a_pack_spares_what_another_one_uses() {
        let dir = tempfile::tempdir().unwrap();
        let put = |p: &Path, n: u64| {
            let p = dir.path().join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::File::create(p).unwrap().set_len(n).unwrap();
        };
        for pack in [ModelPack::Norwegian, ModelPack::English] {
            for s in pack.sources() {
                match s.target {
                    Target::File(p) => put(Path::new(p), s.bytes),
                    Target::Archive(d, files) => files
                        .iter()
                        .for_each(|f| put(&Path::new(d).join(f.name), f.bytes)),
                }
            }
        }
        delete(ModelPack::Norwegian, dir.path()).unwrap();
        assert!(ModelPack::English.is_installed(dir.path()));
        assert!(!ModelPack::Norwegian.is_installed(dir.path()));
        assert!(!whisper_model(dir.path(), "no").exists());
    }

    #[test]
    fn every_source_is_pinned() {
        for s in ModelPack::ALL.iter().flat_map(|p| p.sources()) {
            assert_eq!(s.sha256.len(), 64, "{}", s.url);
            assert!(s.bytes > 0 && s.url.starts_with("https://"));
            assert!(!s.url.contains("/resolve/main/"), "{}", s.url);
        }
    }

    #[test]
    fn installed_means_every_file_at_its_exact_size() {
        let d = tempfile::tempdir().unwrap();
        assert!(!ModelPack::Speakers.is_installed(d.path()));
        std::fs::create_dir_all(d.path().join("speakers")).unwrap();
        for (n, size) in [("model.onnx", 5_992_913), ("voice.onnx", 28_281_165)] {
            let f = std::fs::File::create(d.path().join("speakers").join(n)).unwrap();
            f.set_len(size).unwrap();
        }
        assert!(ModelPack::Speakers.is_installed(d.path()));
        let f = std::fs::File::create(d.path().join("speakers/voice.onnx")).unwrap();
        f.set_len(100).unwrap();
        assert!(!ModelPack::Speakers.is_installed(d.path()));
    }

    fn archive(path: &Path, name: &str, body: &[u8]) {
        let enc = bzip2::write::BzEncoder::new(
            std::fs::File::create(path).unwrap(),
            bzip2::Compression::fast(),
        );
        let mut tar = tar::Builder::new(enc);
        let mut h = tar::Header::new_gnu();
        h.set_size(body.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        tar.append_data(&mut h, name, body).unwrap();
        tar.into_inner().unwrap().finish().unwrap();
    }

    #[test]
    fn unpacks_only_what_matches_the_checksum() {
        const HELLO: &[Packed] = &[Packed {
            name: "a.txt",
            bytes: 5,
            sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
        }];
        let d = tempfile::tempdir().unwrap();
        let (a, out) = (d.path().join("a.tar.bz2"), d.path().join("out"));
        archive(&a, "folder/a.txt", b"hello");
        unpack(&a, &out, HELLO).unwrap();
        assert_eq!(std::fs::read(out.join("a.txt")).unwrap(), b"hello");

        std::fs::remove_file(out.join("a.txt")).unwrap();
        archive(&a, "folder/a.txt", b"hacked");
        assert!(unpack(&a, &out, HELLO).is_err());
        assert!(!out.join("a.txt").exists());
        archive(&a, "folder/b.txt", b"hello");
        assert!(unpack(&a, &out, HELLO).is_err());
    }

    // ── A server to download from ──

    use std::io::BufRead;
    use std::net::{TcpListener, TcpStream};

    const BODY: &str = "hello";
    const SUM: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

    /// Answer each connection with `reply`, given the Range header of the request.
    fn serve(reply: impl Fn(Option<String>, &mut TcpStream) + Send + 'static) -> Source {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut lines = std::io::BufReader::new(stream.try_clone().unwrap()).lines();
                let mut range = None;
                while let Some(Ok(line)) = lines.next() {
                    if line.is_empty() {
                        break;
                    }
                    if let Some(r) = line.to_lowercase().strip_prefix("range: ") {
                        range = Some(r.to_string());
                    }
                }
                reply(range, &mut stream);
            }
        });
        Source {
            url: Box::leak(url.into_boxed_str()),
            bytes: 5,
            sha256: SUM,
            target: Target::File("file"),
        }
    }

    fn answer(stream: &mut TcpStream, status: &str, headers: &str, length: usize, body: &str) {
        let _ = write!(
            stream,
            "HTTP/1.1 {status}\r\n{headers}content-length: {length}\r\nconnection: close\r\n\r\n{body}"
        );
    }

    async fn get(s: &Source, part: &Path, cancel: &AtomicBool) -> AppResult<()> {
        let client = crate::services::http::download_client(Duration::from_millis(300)).unwrap();
        tokio::time::timeout(
            Duration::from_secs(5),
            fetch_to(&client, s, part, cancel, &mut |_| {}),
        )
        .await
        .expect("the download hangs")
    }

    /// Sends two bytes and then nothing, keeping the connection open.
    fn quiet() -> Source {
        serve(|_, stream| {
            answer(stream, "200 OK", "", 5, "he");
            std::thread::sleep(Duration::from_secs(20));
        })
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_server_that_goes_quiet_is_given_up_on_and_what_came_is_kept() {
        let d = tempfile::tempdir().unwrap();
        let part = d.path().join("file.part");
        let e = get(&quiet(), &part, &AtomicBool::new(false)).await;
        assert!(matches!(e, Err(AppError::Network(_))), "{e:?}");
        assert_eq!(std::fs::read(&part).unwrap(), b"he");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn cancel_works_while_nothing_comes() {
        let d = tempfile::tempdir().unwrap();
        let part = d.path().join("file.part");
        let s = quiet();
        let cancel = AtomicBool::new(false);
        let stop = async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            cancel.store(true, Ordering::Relaxed);
        };
        let (e, ()) = tokio::join!(get(&s, &part, &cancel), stop);
        assert!(matches!(e, Err(AppError::Cancelled)), "{e:?}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_download_goes_on_where_it_stopped() {
        let d = tempfile::tempdir().unwrap();
        let part = d.path().join("file.part");
        std::fs::write(&part, "he").unwrap();
        let s = serve(|range, stream| {
            assert_eq!(range.as_deref(), Some("bytes=2-"));
            let headers = "content-range: bytes 2-4/5\r\n";
            answer(stream, "206 Partial Content", headers, 3, "llo");
        });
        get(&s, &part, &AtomicBool::new(false)).await.unwrap();
        assert_eq!(std::fs::read_to_string(&part).unwrap(), BODY);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_server_without_ranges_sends_the_whole_file_again() {
        let d = tempfile::tempdir().unwrap();
        let part = d.path().join("file.part");
        std::fs::write(&part, "xx").unwrap();
        let s = serve(|_, stream| answer(stream, "200 OK", "", 5, BODY));
        get(&s, &part, &AtomicBool::new(false)).await.unwrap();
        assert_eq!(std::fs::read_to_string(&part).unwrap(), BODY);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_wrong_checksum_removes_the_part() {
        let d = tempfile::tempdir().unwrap();
        let part = d.path().join("file.part");
        let s = serve(|_, stream| answer(stream, "200 OK", "", 5, "HELLO"));
        assert!(get(&s, &part, &AtomicBool::new(false)).await.is_err());
        assert!(!part.exists());
    }
}
