/**
 * The open project, its undo history, and saving.
 *
 * Every change to the text is a pure function in the engine — project in, project out — so undo
 * is just keeping the previous one. Changes run one after another, never two at once and none
 * is dropped, so an answer given while the last one is still being applied is not lost.
 *
 * Projects save themselves shortly after each change.
 */
import { create } from "zustand";
import type { Caption } from "./bindings/Caption";
import type { Project } from "./bindings/Project";
import type { Recording } from "./bindings/Recording";
import { api, toError, type EngineError } from "./ipc";

const HISTORY = 100;
/** Changes with the same key this close together are one step to undo, like typing a word. */
const SAME_STEP_MS = 1200;
const SAVE_AFTER_MS = 400;

type Change = (p: Project) => Project | Promise<Project>;

interface State {
  project: Project | null;
  past: Project[];
  future: Project[];
  /** Set when the last save failed. The project is still here, unsaved. */
  saveError: EngineError | null;
}

export const useProjectStore = create<State>(() => ({
  project: null,
  past: [],
  future: [],
  saveError: null,
}));

const { getState: get, setState: set } = useProjectStore;

let line: Promise<unknown> = Promise.resolve();
let lastKey: string | null = null;
let lastAt = 0;
let saved: Project | null = null;
let timer: ReturnType<typeof setTimeout> | undefined;
let onSaved: (r: Recording) => void = () => {};

/** Called with the recording's new state each time its project is saved. */
export function whenSaved(f: (r: Recording) => void) {
  onSaved = f;
}

/** Do `f` when everything asked for before it is done. */
function inLine<T>(f: () => T | Promise<T>): Promise<T> {
  const next = line.then(f, f);
  line = next.catch(() => {});
  return next;
}

/** Keep the old object for every caption that did not change, so its row is not drawn again. */
function reuse(prev: Project, next: Project): Project {
  const old = new Map(prev.captions.map((c) => [c.id, c]));
  const same = (a: Caption, b: Caption) =>
    a === b || JSON.stringify(a) === JSON.stringify(b);
  return {
    ...next,
    captions: next.captions.map((c) => {
      const o = old.get(c.id);
      return o && same(o, c) ? o : c;
    }),
  };
}

/** Change the open project. Throws if the engine refuses, and then nothing has changed. */
export function change(f: Change, key: string | null = null): Promise<void> {
  return inLine(async () => {
    const before = get().project;
    if (!before) return;
    const result = await f(before);
    if (result === before) return;
    const project = reuse(before, result);
    const now = Date.now();
    const sameStep =
      key !== null && key === lastKey && now - lastAt < SAME_STEP_MS;
    lastKey = key;
    lastAt = now;
    const { past } = get();
    set({
      project,
      past: sameStep ? past : [...past, before].slice(-HISTORY),
      future: [],
    });
    saveSoon();
  });
}

function step(from: "past" | "future") {
  return inLine(() => {
    const { project, past, future } = get();
    if (!project) return;
    lastKey = null;
    if (from === "past" && past.length)
      set({
        project: past[past.length - 1],
        past: past.slice(0, -1),
        future: [project, ...future],
      });
    else if (from === "future" && future.length)
      set({
        project: future[0],
        past: [...past, project],
        future: future.slice(1),
      });
    else return;
    saveSoon();
  });
}

export const undo = () => step("past");
export const redo = () => step("future");

function saveSoon() {
  clearTimeout(timer);
  timer = setTimeout(() => void save(), SAVE_AFTER_MS);
}

/** Save now, if there is anything to save. Returns whether it is safely on disk. */
export async function save(): Promise<boolean> {
  clearTimeout(timer);
  const { project } = get();
  if (!project || project === saved) return true;
  try {
    const r = await api.saveProject(project);
    saved = project;
    set({ saveError: null });
    onSaved(r);
    return true;
  } catch (e) {
    set({ saveError: toError(e) });
    return false;
  }
}

/** Show `project`, after saving the one that was open. Throws if that cannot be saved. */
export function open(project: Project | null): Promise<void> {
  return inLine(async () => {
    if (!(await save())) throw get().saveError;
    lastKey = null;
    saved = project;
    set({ project, past: [], future: [], saveError: null });
  });
}
