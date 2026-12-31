#!/usr/bin/env node
// Put llama.cpp's `llama-server` in src-tauri/llama/<arch>/, where the bundler takes it from.
// It is the program that translates on the user's own machine.
//
// Same rules as fetch-ffmpeg.mjs: one pinned version, straight from the publisher's GitHub
// release, and the archive must match its SHA-256 before a byte of it is unpacked.
//
// llama.cpp publishes nothing for Intel Macs, so the app hides translation there.
//
// On macOS the files are signed one by one, because the bundler does not sign what lies among
// the resources and Apple refuses to notarize an app with an unsigned program in it. Set
// APPLE_SIGNING_IDENTITY for a release. Without it they keep the signature they came with,
// which is enough to run on the machine that built them.
//
// --force fetches again.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const BUILD = "b13841";
const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const cache = join(root, "node_modules", ".cache", "sundayedit-llama");
const force = process.argv.includes("--force");

const macLibs = [
  "libllama-server-impl",
  "libllama-common.1",
  "libmtmd.1",
  "libllama.1",
  "libggml.1",
  "libggml-base.1",
  "libggml-cpu.1",
  "libggml-blas.1",
  "libggml-metal.1",
  "libggml-rpc.1",
].map((n) => `${n}.dylib`);

const SOURCES = {
  darwin: {
    // The macOS release is built on Apple Silicon.
    arch: "aarch64",
    archive: `llama-${BUILD}-bin-macos-arm64.tar.gz`,
    sha256: "9aefa3f54b57892c782f4a51b0fc1b7b0b73d7a929a7670a80c43b4f381f4372",
    program: "llama-server",
    wanted: (f) => ["llama-server", "LICENSE", ...macLibs].includes(f),
  },
  win32: {
    // The Vulkan build also holds the plain processor versions, for machines without a GPU.
    arch: "x86_64",
    archive: `llama-${BUILD}-bin-win-vulkan-x64.zip`,
    sha256: "26340f45a98f0ebf674db2b4da4ad23be6d28f1fa6fd94cf32024819e15e8b9d",
    program: "llama-server.exe",
    wanted: (f) =>
      f === "llama-server.exe" || f.endsWith(".dll") || /^LICENSE/.test(f),
  },
};

const fail = (message) => {
  console.error(`✗ ${message}`);
  process.exit(1);
};
const sha256 = (file) =>
  createHash("sha256").update(readFileSync(file)).digest("hex");

const source = SOURCES[process.platform];
if (!source) fail(`SundayEdit is not made for ${process.platform}`);
const out = join(root, "src-tauri", "llama", source.arch);
const program = join(out, source.program);
const stamp = join(out, "build.txt");

if (force || !existsSync(stamp) || readFileSync(stamp, "utf8") !== BUILD) {
  const archive = join(cache, source.archive);
  if (force || !existsSync(archive) || sha256(archive) !== source.sha256) {
    const url = `https://github.com/ggml-org/llama.cpp/releases/download/${BUILD}/${source.archive}`;
    console.log(`↓ ${url}`);
    const reply = await fetch(url, { signal: AbortSignal.timeout(600_000) });
    if (!reply.ok) fail(`${url}: HTTP ${reply.status}`);
    mkdirSync(cache, { recursive: true });
    writeFileSync(archive, Buffer.from(await reply.arrayBuffer()));
    const got = sha256(archive);
    if (got !== source.sha256) {
      rmSync(archive);
      fail(
        `${source.archive}: SHA-256 is ${got}, expected ${source.sha256}. Not unpacked.`,
      );
    }
  }

  const unpacked = join(cache, "unpacked");
  rmSync(unpacked, { recursive: true, force: true });
  mkdirSync(unpacked, { recursive: true });
  // Windows has bsdtar, which reads zip. By full path: Git puts another `tar` first.
  const tar =
    process.platform === "win32"
      ? join(process.env.SystemRoot, "System32", "tar.exe")
      : "tar";
  execFileSync(tar, ["-xf", archive, "-C", unpacked]);

  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  for (const f of readdirSync(unpacked, { recursive: true })) {
    if (!source.wanted(basename(f))) continue;
    // Copying follows links, so every library becomes one plain file under the name it is
    // loaded by.
    copyFileSync(join(unpacked, f), join(out, basename(f)));
  }
  rmSync(unpacked, { recursive: true, force: true });
  if (!existsSync(program))
    fail(`${source.archive} holds no ${source.program}`);
  chmodSync(program, 0o755);
  writeFileSync(stamp, BUILD);
}

const identity = process.env.APPLE_SIGNING_IDENTITY;
if (process.platform === "darwin" && identity) {
  const release =
    identity === "-" ? [] : ["--options", "runtime", "--timestamp"];
  const code = readdirSync(out).filter((f) => f.endsWith(".dylib"));
  for (const f of [...code, source.program])
    execFileSync(
      "codesign",
      ["--force", ...release, "--sign", identity, join(out, f)],
      { stdio: "inherit" },
    );
}

// The proof that all its libraries came along.
try {
  execFileSync(program, ["--version"], { stdio: "pipe", timeout: 60_000 });
} catch (e) {
  fail(`${source.program} does not run: ${e.stderr || e.message}`);
}
console.log(`✓ llama-server ${BUILD} (${source.arch})`);
