/** Everything the UI asks the engine for. `tests/ipc_command_parity.rs` checks it. */
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { ExportConfig } from "./bindings/ExportConfig";
import type { ExportedFile } from "./bindings/ExportedFile";
import type { ExportProgress } from "./bindings/ExportProgress";
import type { ExportRequest } from "./bindings/ExportRequest";
import type { FindMatch } from "./bindings/FindMatch";
import type { FindOptions } from "./bindings/FindOptions";
import type { ImportedProject } from "./bindings/ImportedProject";
import type { ImportRequest } from "./bindings/ImportRequest";
import type { ModelPack } from "./bindings/ModelPack";
import type { ModelPackInfo } from "./bindings/ModelPackInfo";
import type { NewFile } from "./bindings/NewFile";
import type { OpenedProject } from "./bindings/OpenedProject";
import type { PackProgress } from "./bindings/PackProgress";
import type { Project } from "./bindings/Project";
import type { QueueEvent } from "./bindings/QueueEvent";
import type { Recording } from "./bindings/Recording";
import type { RecordingSettings } from "./bindings/RecordingSettings";
import type { Settings } from "./bindings/Settings";
import type { Style } from "./bindings/Style";
import type { Term } from "./bindings/Term";
import type { TranslatedBatch } from "./bindings/TranslatedBatch";
import type { WordList } from "./bindings/WordList";

/** What went wrong, with a code the UI has words for. */
export class EngineError extends Error {
  constructor(
    readonly code: string,
    message: string,
  ) {
    super(message);
  }
}

export function toError(e: unknown): EngineError {
  if (e instanceof EngineError) return e;
  if (e && typeof e === "object" && "code" in e && "message" in e)
    return new EngineError(String(e.code), String(e.message));
  return new EngineError("internal", String(e));
}

async function call<T>(cmd: string, args?: Record<string, unknown>) {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw toError(e);
  }
}

export interface AccountStatus {
  signed_in: boolean;
  email: string | null;
}

export const api = {
  // Recordings
  recordings: () => call<Recording[]>("recordings"),
  acceptedExtensions: () => call<string[]>("accepted_extensions"),
  inspectFiles: (paths: string[]) =>
    call<NewFile[]>("inspect_files", { paths }),
  addRecordings: (files: NewFile[], settings: RecordingSettings) =>
    call<Recording[]>("add_recordings", { files, settings }),
  changeRecording: (id: string, name: string, settings: RecordingSettings) =>
    call<Recording>("change_recording", { id, name, settings }),
  lastChoice: () => call<RecordingSettings | null>("last_choice"),
  pause: (id: string) => call<Recording>("pause_recording", { id }),
  resume: (id: string, language: string | null = null, sameLanguage = false) =>
    call<Recording>("resume_recording", { id, language, sameLanguage }),
  relinkRecording: (id: string, path: string) =>
    call<Recording>("relink_recording", { id, path }),
  removeRecording: (id: string) => call<null>("remove_recording", { id }),
  loudness: async (id: string) =>
    new Uint8Array(await call<ArrayBuffer>("loudness", { id })),
  doubtMarks: (id: string) => call<number[]>("doubt_marks", { id }),
  soundFile: (id: string) => call<string>("sound_file", { id }),

  // Projects
  openProject: (id: string) => call<OpenedProject>("open_project", { id }),
  saveProject: (project: Project) =>
    call<Recording>("save_project", { project }),
  relinkProject: (project: Project, path: string) =>
    call<Project>("relink_project", { project, path }),
  importProject: (path: string) =>
    call<ImportedProject>("import_project", { path }),

  // Changes to the text: project in, project out
  answer: (project: Project, id: string, answer: string) =>
    call<Project>("answer_question", { project, id, answer }),
  skip: (project: Project, id: string) =>
    call<Project>("skip_question", { project, id }),
  setText: (project: Project, captionId: string, text: string) =>
    call<Project>("set_caption_text", { project, captionId, text }),
  split: (project: Project, captionId: string, wordIndex: number) =>
    call<Project>("split_caption", { project, captionId, wordIndex }),
  merge: (project: Project, captionIds: string[]) =>
    call<Project>("merge_captions", { project, captionIds }),
  deleteCaption: (project: Project, captionId: string) =>
    call<Project>("delete_caption", { project, captionId }),
  resize: (
    project: Project,
    captionId: string,
    startMs: number,
    endMs: number,
  ) => call<Project>("resize_caption", { project, captionId, startMs, endMs }),
  setSpeaker: (project: Project, captionId: string, name: string) =>
    call<Project>("set_speaker", { project, captionId, name }),
  renameSpeaker: (project: Project, speakerId: string, name: string) =>
    call<Project>("rename_speaker", { project, speakerId, name }),
  setSpeakerColor: (project: Project, speakerId: string, color: string) =>
    call<Project>("set_speaker_color", { project, speakerId, color }),
  find: (project: Project, options: FindOptions) =>
    call<FindMatch[]>("find_text", { project, options }),
  replace: (project: Project, options: FindOptions, replacement: string) =>
    call<Project>("replace_text", { project, options, replacement }),

  // Style, export, translation
  looks: () => call<Style[]>("looks"),
  saveDefaultStyle: (style: Style, config: ExportConfig) =>
    call<null>("save_default_style", { style, config }),
  previewFrame: (project: Project, atMs: number) =>
    call<ArrayBuffer>("preview_frame", { project, atMs }),
  filesInTheWay: (project: Project, request: ExportRequest) =>
    call<string[]>("files_in_the_way", { project, request }),
  exportFiles: (project: Project, request: ExportRequest) =>
    call<ExportedFile[]>("export_files", { project, request }),
  cancelExport: () => call<null>("cancel_export"),
  sendBack: (returnTo: string, sidecarPath: string, recordingPath: string) =>
    call<null>("send_back", { returnTo, sidecarPath, recordingPath }),
  translate: (
    project: Project,
    language: string,
    captionIds: string[] | null,
  ) => call<null>("translate_project", { project, language, captionIds }),
  cancelTranslation: () => call<null>("cancel_translation"),

  // Word lists
  wordLists: () => call<WordList[]>("word_lists"),
  saveWordList: (id: string | null, name: string) =>
    call<string>("save_word_list", { id, name }),
  deleteWordList: (id: string) => call<null>("delete_word_list", { id }),
  saveTerm: (listId: string, term: Term) =>
    call<Term>("save_term", { listId, term }),
  deleteTerm: (id: string) => call<null>("delete_term", { id }),
  remember: (listId: string, answer: string, heard: string) =>
    call<Term | null>("remember_answer", { listId, answer, heard }),

  // Models and settings
  packs: () => call<ModelPackInfo[]>("model_packs"),
  freeSpace: () => call<number>("free_space"),
  downloadPack: (pack: ModelPack) => call<null>("download_pack", { pack }),
  cancelDownload: () => call<null>("cancel_download"),
  deletePack: (pack: ModelPack) => call<null>("delete_pack", { pack }),
  settings: () => call<Settings>("settings"),
  saveSettings: (settings: Settings) =>
    call<null>("save_settings", { settings }),
  account: () => call<AccountStatus>("sunday_account_status"),
  signOut: () => call<null>("sunday_sign_out"),
  parseImport: (url: string) =>
    call<ImportRequest>("deeplink_parse_import", { url }),
};

export interface Events {
  queue: QueueEvent;
  pack: PackProgress;
  export: ExportProgress;
  translated: TranslatedBatch;
  "deep-link://import": string;
}

export function on<K extends keyof Events>(
  event: K,
  f: (payload: Events[K]) => void,
) {
  return listen<Events[K]>(event, (e) => f(e.payload));
}

/** An address the page can play or show a file on disk from. */
export const fileUrl = (path: string) => convertFileSrc(path);
