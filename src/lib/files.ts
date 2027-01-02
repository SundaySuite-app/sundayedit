import { open } from "@tauri-apps/plugin-dialog";
import { addFiles, attempt } from "./app";
import { api } from "./ipc";

async function choose(multiple: boolean, projects: boolean) {
  const extensions = await api.acceptedExtensions();
  if (projects) extensions.push("sundayedit");
  const got = await open({
    multiple,
    filters: [{ name: "Video", extensions }],
  });
  return got === null ? [] : [got].flat();
}

/** Ask for recordings to add. */
export const chooseFiles = () =>
  attempt(async () => {
    const paths = await choose(true, true);
    if (paths.length) await addFiles(paths);
  });

/** Ask where a recording that was moved is now. */
export const chooseVideo = () =>
  attempt(async () => (await choose(false, false))[0]);

export const chooseFolder = (defaultPath: string) =>
  attempt(
    async () => (await open({ directory: true, defaultPath })) ?? undefined,
  );
