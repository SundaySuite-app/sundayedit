/** What the whole app shares: where the user is, the recordings, models and settings. */
import { create } from "zustand";
import type { ExportedFile } from "./bindings/ExportedFile";
import type { ExportProgress } from "./bindings/ExportProgress";
import type { ExportRequest } from "./bindings/ExportRequest";
import type { ModelPack } from "./bindings/ModelPack";
import type { ModelPackInfo } from "./bindings/ModelPackInfo";
import type { NewFile } from "./bindings/NewFile";
import type { PackProgress } from "./bindings/PackProgress";
import type { Project } from "./bindings/Project";
import type { Recording } from "./bindings/Recording";
import type { RecordingSettings } from "./bindings/RecordingSettings";
import type { Settings } from "./bindings/Settings";
import type { TranslatedBatch } from "./bindings/TranslatedBatch";
import { errorText, fileName } from "./format";
import { setLang, t } from "./i18n";
import { api, on, toError } from "./ipc";
import { rewind } from "./player";
import { findUpdate, relaunch, type Update } from "./updater";
import {
  change,
  open as openInStore,
  save,
  useProjectStore,
  whenSaved,
} from "./useProjectStore";

export type StepName = "ask" | "fix" | "style" | "translate" | "export";

export type View =
  | { name: "welcome" | "recordings" | "wordLists" | "settings" }
  | {
      name: "new";
      files?: NewFile[];
      /** Filled in by the app that sent the recording here. */
      start?: Partial<RecordingSettings>;
      /** A recording in the queue whose choices are to be changed. */
      edit?: Recording;
    }
  | { name: "listening"; id: string }
  | { name: "project"; id: string; step: StepName };

export interface Notice {
  title: string;
  text?: string;
  bad: boolean;
}

export interface Translating {
  projectId: string;
  language: string;
  done: number;
  total: number;
}

interface App {
  started: boolean;
  view: View;
  recordings: Recording[];
  /** The text so far of recordings being listened to. */
  texts: Record<string, string>;
  /** When we first saw a recording being worked on, and how far it was. */
  pace: Record<string, { at: number; from: number }>;
  packs: ModelPackInfo[];
  download: PackProgress | null;
  settings: Settings;
  videoMissing: boolean;
  foundAt: string | null;
  translating: Translating | null;
  exporting: { projectId: string; now: ExportProgress | null } | null;
  notice: Notice | null;
  /** A newer version, found at startup or on request. */
  update: Update | null;
}

export const useApp = create<App>(() => ({
  started: false,
  view: { name: "recordings" },
  recordings: [],
  texts: {},
  pace: {},
  packs: [],
  download: null,
  settings: { first_round: 15, autoplay: true, ui_language: "no" },
  videoMissing: false,
  foundAt: null,
  translating: null,
  exporting: null,
  notice: null,
  update: null,
}));

const { getState: get, setState: set } = useApp;

export function say(title: string, text?: string) {
  set({ notice: { title, text, bad: false } });
}

export function fail(e: unknown) {
  const error = toError(e);
  if (error.code === "cancelled") return;
  console.error(error);
  set({ notice: { title: errorText(error, t), bad: true } });
}

/** Run something the user asked for, and tell them if it did not work. */
export async function attempt<R>(f: () => Promise<R>): Promise<R | undefined> {
  try {
    return await f();
  } catch (e) {
    fail(e);
    return undefined;
  }
}

/** Share of the whole job each step takes. Measured on an M1 Pro. */
const STEPS = {
  prepare: [0, 0.02],
  first: [0.02, 0.4],
  second: [0.42, 0.4],
  speakers: [0.82, 0.17],
  questions: [0.99, 0.01],
} as const;

/** How far a recording has come, 0..1. */
export function overall(r: Recording): number {
  const [from, share] = STEPS[r.step];
  return from + share * r.progress;
}

/** Minutes left, judged by the pace so far. Undefined until there is enough to go by. */
export function minutesLeft(r: Recording): number | undefined {
  const p = get().pace[r.id];
  if (!p || r.state !== "working") return undefined;
  const now = overall(r);
  const gone = Date.now() - p.at;
  if (now - p.from < 0.05 || gone < 5000) return undefined;
  return (gone * (1 - now)) / (now - p.from) / 60_000;
}

export function upsert(r: Recording) {
  set((s) => {
    const known = s.recordings.some((x) => x.id === r.id);
    const { [r.id]: old, ...others } = s.pace;
    return {
      recordings: known
        ? s.recordings.map((x) => (x.id === r.id ? r : x))
        : [...s.recordings, r],
      pace:
        r.state === "working"
          ? { ...others, [r.id]: old ?? { at: Date.now(), from: overall(r) } }
          : others,
    };
  });
}

export const useRecording = (id: string) =>
  useApp((s) => s.recordings.find((r) => r.id === id));

/** Leave the open project, if any, and go to `view`. */
export async function go(view: View) {
  const now = get().view;
  if (now.name === "project" && view.name === "project" && now.id === view.id) {
    set({ view });
    return;
  }
  try {
    if (view.name === "project") {
      const o = await api.openProject(view.id);
      await openInStore(o.project);
      rewind();
      set({ videoMissing: o.video_missing, foundAt: o.found_at, view });
    } else {
      await openInStore(null);
      set({ view });
    }
  } catch (e) {
    fail(e);
  }
}

/** Open a recording where the user left off. */
export function openRecording(r: Recording) {
  if (r.state !== "ready") return go({ name: "listening", id: r.id });
  return go({
    name: "project",
    id: r.id,
    step: r.open_questions > 0 ? "ask" : "fix",
  });
}

/** Use the video at `path` for the open project from now on. */
export async function relink(path: string) {
  await change((p) => api.relinkProject(p, path));
  set({ videoMissing: false, foundAt: null });
  rewind();
}

export const isInstalled = (packs: ModelPackInfo[], pack: ModelPack) =>
  packs.some((p) => p.pack === pack && p.installed);

export const packFor = (language: string): ModelPack =>
  language === "en" ? "english" : "norwegian";

export async function loadPacks() {
  set({ packs: await api.packs() });
}

/** Download packs one after another. Stops at the first that fails or is stopped. */
export async function download(packs: ModelPack[]) {
  if (get().download) return;
  for (const pack of packs) {
    const total = get().packs.find((p) => p.pack === pack)?.download_bytes ?? 0;
    set({ download: { pack, done_bytes: 0, total_bytes: total } });
    const ok = await attempt(async () => {
      await api.downloadPack(pack);
      return true;
    });
    set({ download: null });
    await attempt(loadPacks);
    if (!ok) return;
    // Recordings that stopped for want of this can go on.
    for (const r of get().recordings)
      if (r.error === "models_missing") await attempt(() => api.resume(r.id));
  }
}

export async function saveSettings(patch: Partial<Settings>) {
  const settings = { ...get().settings, ...patch };
  set({ settings });
  setLang(settings.ui_language === "en" ? "en" : "no");
  await attempt(() => api.saveSettings(settings));
}

/** Add files the user dropped or chose. Old projects are brought in as copies. */
export async function addFiles(paths: string[]) {
  const projects = paths.filter((p) => p.toLowerCase().endsWith(".sundayedit"));
  for (const path of projects) {
    const got = await attempt(() => api.importProject(path));
    if (!got) continue;
    upsert(got.recording);
    say(
      t("importedTitle", { x: got.recording.name }),
      got.had_editing ? t("importedEditing") : undefined,
    );
  }
  const others = paths.filter((p) => !projects.includes(p));
  if (!others.length) {
    if (projects.length) await go({ name: "recordings" });
    return;
  }
  const files: NewFile[] = [];
  for (const path of others) {
    try {
      files.push(...(await api.inspectFiles([path])));
    } catch (e) {
      set({
        notice: {
          title: fileName(path),
          text: errorText(toError(e), t),
          bad: true,
        },
      });
    }
  }
  if (!files.length) return;
  const { view } = get();
  if (view.name === "new" && !view.edit) {
    const old = view.files ?? [];
    const fresh = files.filter((f) => !old.some((o) => o.path === f.path));
    set({ view: { ...view, files: [...old, ...fresh] } });
  } else await go({ name: "new", files });
}

function withLines(p: Project, b: TranslatedBatch): Project {
  const old = p.translations.find((x) => x.language === b.language);
  const fresh = new Map(b.lines.map((l) => [l.caption_id, l]));
  const lines = [
    ...(old?.lines ?? []).filter((l) => !fresh.has(l.caption_id)),
    ...b.lines,
  ];
  return {
    ...p,
    translations: [
      ...p.translations.filter((x) => x !== old),
      { language: b.language, lines },
    ],
  };
}

let kept: Promise<unknown> = Promise.resolve();

/** Put translated lines in their project, also when the user has gone on to something else. */
function keepLines(b: TranslatedBatch) {
  set((s) =>
    s.translating
      ? {
          translating: {
            ...s.translating,
            done: s.translating.done + b.lines.length,
          },
        }
      : s,
  );
  kept = kept
    .then(async () => {
      if (useProjectStore.getState().project?.id === b.project_id)
        return change((p) => withLines(p, b), "translate");
      const { project } = await api.openProject(b.project_id);
      upsert(await api.saveProject(withLines(project, b)));
    })
    .catch(fail);
}

export async function startTranslation(
  p: Project,
  language: string,
  captionIds: string[] | null,
) {
  if (get().translating) return;
  const total = captionIds?.length ?? p.captions.length;
  set({ translating: { projectId: p.id, language, done: 0, total } });
  await attempt(() => api.translate(p, language, captionIds));
  await kept;
  set({ translating: null });
}

/** Make the files. Returns them, or nothing if it failed or was stopped. */
export async function exportFiles(
  p: Project,
  request: ExportRequest,
): Promise<ExportedFile[] | undefined> {
  if (get().exporting) return undefined;
  set({ exporting: { projectId: p.id, now: null } });
  const files = await attempt(() => api.exportFiles(p, request));
  set({ exporting: null });
  const { view } = get();
  if (files && !(view.name === "project" && view.id === p.id))
    say(p.name, t("savedN", { n: files.length }));
  return files;
}

/** True while something is being done that a restart would cut off. */
export const isBusy = (s: App) =>
  !!(s.download || s.translating || s.exporting) ||
  s.recordings.some((r) => r.state === "working");

/** Download the new version and restart in it. Never while work is going on. */
export async function installUpdate(update: Update) {
  if (isBusy(get())) return;
  await attempt(async () => {
    await update.download();
    // Something may have been started while it came.
    if (isBusy(get()) || !(await save())) return;
    await update.install();
    await relaunch();
  });
}

/** Load everything and start listening to the engine. */
export async function start() {
  await Promise.all([
    on("queue", (e) => {
      if (e.kind === "recording") upsert(e.data);
      else set((s) => ({ texts: { ...s.texts, [e.data.id]: e.data.text } }));
    }),
    on("pack", (p) => set((s) => (s.download ? { download: p } : s))),
    on("export", (now) =>
      set((s) => (s.exporting ? { exporting: { ...s.exporting, now } } : s)),
    ),
    on("translated", keepLines),
    on("deep-link://import", (url) => void attempt(() => fromLink(url))),
  ]);
  whenSaved(upsert);
  const [recordings, packs, settings] = await Promise.all([
    api.recordings(),
    api.packs(),
    api.settings(),
  ]);
  setLang(settings.ui_language === "en" ? "en" : "no");
  const canListen = packs.some(
    (p) => p.installed && ["norwegian", "english"].includes(p.pack),
  );
  recordings.forEach(upsert);
  set({
    packs,
    settings,
    started: true,
    view: {
      name: canListen || recordings.length ? "recordings" : "welcome",
    },
  });
  // Quietly: without a network there is nothing to say.
  void findUpdate()
    .then((update) => update && set({ update }))
    .catch(() => {});
}

async function fromLink(url: string) {
  const r = await api.parseImport(url);
  const files = await api.inspectFiles([r.path]);
  const topic = [r.context, r.glossary.join(", ")].filter(Boolean).join(" ");
  const language = r.language && /^(no|nb|nn|en)/.exec(r.language)?.[0];
  await go({
    name: "new",
    files,
    start: {
      topic,
      return_to: r.return_to,
      ...(language && { language: language === "nb" ? "no" : language }),
    },
  });
}

/** Before the window closes. */
export const finish = save;
