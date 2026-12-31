/** New versions, from the signed list on GitHub (see `tauri.conf.json`). */
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { save } from "./useProjectStore";

export type { Update };

/** The newer version, or null if this is the newest. */
export const findUpdate = (): Promise<Update | null> => check();

export async function installAndRelaunch(update: Update): Promise<void> {
  if (!(await save())) return;
  await update.downloadAndInstall();
  await relaunch();
}
