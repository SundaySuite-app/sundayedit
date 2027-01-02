# Distribution and auto-update

SundayEdit ships as signed installers for macOS and Windows, with auto-update
over GitHub Releases. This doc is the checklist to make the pipeline live —
the code/config is already in place, what's left is **secrets and accounts**
only you can provide.

## How it works

1. You write `docs/release-notes/vX.Y.Z.md` — the text the user reads in the
   update banner — and push a version tag (`vX.Y.Z`). CI refuses the PR without
   the note, and `release.yml` refuses the tag. See
   [release-notes/README.md](release-notes/README.md).
2. `.github/workflows/release.yml` builds on macOS (universal) and Windows,
   signs + notarizes (macOS), signs the updater bundle, and creates a
   **draft** GitHub Release with the installers and `latest.json`.
3. You review the draft and publish it.
4. Installed apps check `https://github.com/richardfossland/sundayedit/releases/latest/download/latest.json`
   when they start (and from «Settings» on request), and show the version and the
   release note on the recordings page. Installing waits until nothing is being
   listened to, translated, exported or downloaded, and the signature is verified
   against the public key embedded in `tauri.conf.json`. A check that fails at
   startup says nothing.

A tag with a hyphen (`v1.0.0-beta.1`) is published as a prerelease, and GitHub
never counts a prerelease as «latest»: installed apps are not offered it, and a
beta is not offered the next beta. Testers download those by hand.

The updater **public** key is committed in `tauri.conf.json`
(`plugins.updater.pubkey`). The matching **private** key was generated to
`~/.tauri/sundayedit_updater.key` (with an empty password) and is NOT in the
repo. Keep it safe — losing it means existing installs can no longer
auto-update (they'd need a manual reinstall with a new key).

## Required GitHub repository secrets

Settings → Secrets and variables → Actions → New repository secret.

### Updater (required — without these the release build fails)

| Secret                               | Value                                                                                                                                                              |
| ------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `TAURI_SIGNING_PRIVATE_KEY`          | Contents of `~/.tauri/sundayedit_updater.key`. Copy without echoing it: `cat ~/.tauri/sundayedit_updater.key \| pbcopy`, then paste.                               |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | The password for that key. It was generated with an **empty** password, so set this secret to an empty string (or regenerate the key with a password — see below). |

### macOS code signing + notarization (you already do this for SundayRec)

| Secret                       | Value                                                                                                                        |
| ---------------------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| `APPLE_CERTIFICATE`          | Base64 of your "Developer ID Application" cert exported as `.p12`: `base64 -i cert.p12 \| pbcopy`.                           |
| `APPLE_CERTIFICATE_PASSWORD` | The password you set when exporting the `.p12`.                                                                              |
| `APPLE_SIGNING_IDENTITY`     | e.g. `Developer ID Application: Richard Fossland (TEAMID)`. Find it with `security find-identity -v -p codesigning`.         |
| `APPLE_ID`                   | Your Apple Developer account email.                                                                                          |
| `APPLE_PASSWORD`             | An **app-specific password** (appleid.apple.com → Sign-In and Security → App-Specific Passwords), not your account password. |
| `APPLE_TEAM_ID`              | Your 10-character Apple Team ID.                                                                                             |

### Windows code signing (deferred — see below)

Not wired yet. The pipeline currently produces an **unsigned** Windows
installer (it still works, but SmartScreen will warn). To add it, see
"Windows signing" below and add the relevant secrets.

## Cut a release

```bash
# bump version in package.json AND src-tauri/tauri.conf.json + Cargo.toml
# (keep them in sync), then:
git tag v0.2.0
git push origin v0.2.0
```

Watch the `release` workflow, then publish the draft Release it created.

> First release: there is no `latest.json` yet, so the check fails and the app
> says nothing at startup (in «Settings» it says it could not check). Auto-update
> works from the release _after_ the first one.

## Regenerating the updater key with a password (optional, recommended)

```bash
npx tauri signer generate -w ~/.tauri/sundayedit_updater.key -f   # prompts for a password
```

Then update `plugins.updater.pubkey` in `tauri.conf.json` with the new
public key, and update the `TAURI_SIGNING_PRIVATE_KEY` /
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` secrets. Note: rotating the key means
apps signed with the old key won't accept updates signed with the new one —
only do this before you have real users.

## ffmpeg sidecar (wired)

ffmpeg + ffprobe are bundled as Tauri `externalBin` sidecars, so import,
waveform, and burn-in work without a system ffmpeg:

- `bundle.externalBin` in `tauri.conf.json` lists `binaries/ffmpeg` +
  `binaries/ffprobe`.
- At runtime `services/video.rs` resolves the binary next to the app
  executable first (the bundled sidecar), then falls back to PATH, with a
  `SUNDAYEDIT_FFMPEG` / `SUNDAYEDIT_FFPROBE` env override for dev/tests.
- The binaries are **not committed** (too large). Fetch them before every
  build: `node scripts/fetch-ffmpeg.mjs` — it downloads **ffmpeg 9.0.1** (the
  same pinned release SundayRec and SundaySync ship) from
  ffmpeg.martin-riedl.de (macOS/Linux) and gyan.dev (Windows), checks every
  archive against the publisher's SHA-256 and every unpacked binary against
  `scripts/ffmpeg-checksums.json`, and writes them into `src-tauri/binaries/`
  with the Rust target-triple suffix. CI runs this automatically (see
  `release.yml`); each runner fetches its own platform's binaries. (Until
  2026-09 this copied the `ffmpeg-static` 6.1.1 + `@ffprobe-installer`
  binaries, whose postinstall download had no integrity check.)

> **Licensing:** these are GPL ffmpeg builds (martin-riedl and gyan's
> "essentials" are GPL, as the ffmpeg-static builds were). Before any
> _public_ release, confirm GPL compliance (offer the corresponding source)
> or swap to an LGPL/own build. Fine for private test builds.

> macOS release builds are **universal** (arm64 + `x86_64` in one app/DMG,
> `tauri build --target universal-apple-darwin`). The fetch script's
> `--universal` flag fetches BOTH macOS architectures from martin-riedl and
> `lipo`s each pair into `ffmpeg-universal-apple-darwin` etc. — a universal
> build needs both the per-arch sidecars (tauri-build validates each cargo
> slice) and the `-universal` ones (the bundler). The Intel slice cannot be
> run on an Apple Silicon runner, so the script refuses to bundle it unless
> its hash is pinned, and checks its Mach-O arch instead of running it. Both
> slices together are ~160 MB per binary (ffmpeg-static was smaller).
> On Intel Macs Whisper runs on the processor (Metal is Apple Silicon only
> upstream), with an instruction baseline every Intel Mac has — see
> `src-tauri/cmake/ggml-ci-portable.cmake`.

## llama-server (wired)

Translation runs `llama-server` from llama.cpp as its own process.

- `node scripts/fetch-llama.mjs` fetches one pinned release, checks its
  SHA-256, and puts the needed files in `src-tauri/llama/<arch>/`. They are not
  committed. `bundle.resources` packs the folder. `npm run sidecars` fetches
  this and ffmpeg.
- It is a program with its own libraries, not one file, so it is a resource and
  not an `externalBin`. The bundler does not sign programs among resources.
  The script signs each file when `APPLE_SIGNING_IDENTITY` is set, and
  `release.yml` puts the certificate in a temporary keychain first.
- macOS on Apple Silicon and Windows x64 only. There is no build for Intel
  Macs; the app leaves translation out there.
- **The signing step has not run in CI yet.** Try it with a manual
  `workflow_dispatch` before the first tag.

## Deferred — required before a real public 1.0

These are intentionally **not** wired yet (they need binaries/infra, not just
config):

- **Windows code signing.** Import a code-signing cert on the runner (or use
  Azure Trusted Signing) and set `bundle.windows.certificateThumbprint` /
  the signing env. EV cert avoids SmartScreen warnings.
- **Beta channel.** A version with a hyphen (`v1.0.0-beta.1`) becomes a GitHub
  prerelease, which installed apps are not offered. Beta testers install it by
  hand and are not offered the next beta; that needs a second updater endpoint.
- **End-to-end update test.** Build vX, install it, publish vX+1, confirm the
  in-app banner downloads + relaunches into the new version before any public
  announcement.

## Local production build (unsigned, for smoke-testing the bundle)

```bash
npm ci
npm run sidecars                             # ffmpeg, ffprobe and llama-server
npm run tauri build -- --features whisper    # without the feature it cannot listen
```

Artifacts land in `src-tauri/target/release/bundle/`.

For a release-like **universal** macOS bundle (needs both rust targets:
`rustup target add aarch64-apple-darwin x86_64-apple-darwin`):

```bash
node scripts/fetch-ffmpeg.mjs --universal && node scripts/fetch-llama.mjs
CMAKE_PROJECT_TOP_LEVEL_INCLUDES="$PWD/src-tauri/cmake/ggml-ci-portable.cmake" \
  npm run tauri build -- --target universal-apple-darwin --features whisper
```

Artifacts land in `src-tauri/target/universal-apple-darwin/release/bundle/`.

## Notarization: how the switch works (and two traps)

`release.yml` notarizes **only on a tag push**. A manual `workflow_dispatch`
run deliberately does not, which is the escape hatch for shipping while
Apple's Program License Agreement is unsigned (notarytool answers HTTP 403
until it is accepted, failing the macOS job _after_ a clean build and
code-sign). Nothing needs to be toggled when the agreement is accepted —
tag a release and notarization happens again.

Two traps this cost us a build each to learn:

1. **Setting `APPLE_ID: ''` does not disable notarization.** An empty-but-
   defined environment variable still reads as `Ok("")` on the Tauri side,
   so the bundler enters the notarize path and then dies on
   `Team ID must be at least 3 characters`. The variables have to not exist
   at all — hence the conditional step that exports them via `$GITHUB_ENV`.
2. **A `type: boolean` workflow input cannot be compared to a literal.**
   GitHub casts both sides to a number, so `"true"` and `"false"` both
   become NaN and neither equals `true`. A notarize toggle built that way
   would silently mean its default forever. The rule is positional instead.

An un-notarized build is still signed with the Developer ID cert and runs;
Gatekeeper shows a first-open warning (right-click → **Open**, or
`xattr -cr /Applications/SundayEdit.app`). Auto-update is unaffected — the
updater verifies its own minisign signature against the pubkey in
`tauri.conf.json`.
