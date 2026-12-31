import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "./bindings/Project";
import { caption, project } from "./testProject";

const saved: Project[] = [];
let failing = false;
vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (p: string) => p,
  invoke: (cmd: string, args: { project: Project }) => {
    if (cmd !== "save_project") throw new Error(cmd);
    if (failing) return Promise.reject({ code: "disk_full", message: "full" });
    saved.push(args.project);
    return Promise.resolve({ id: args.project.id });
  },
}));

const store = await import("./useProjectStore");
const { change, open, redo, save, undo, useProjectStore } = store;
const text = () => useProjectStore.getState().project?.name;
const rename = (to: string) => (p: Project) => ({ ...p, name: to });

describe("the open project", () => {
  beforeEach(async () => {
    failing = false;
    await open(null).catch(() => {});
    useProjectStore.setState({ project: null, saveError: null });
    await open(project({ captions: [caption("a", 0, 900, "hei du")] }));
    saved.length = 0;
  });

  it("can be undone and redone", async () => {
    await change(rename("to"));
    await change(rename("tre"));
    await undo();
    expect(text()).toBe("to");
    await undo();
    expect(text()).toBe("Preken");
    await redo();
    expect(text()).toBe("to");
    await change(rename("ny"));
    await redo();
    expect(text()).toBe("ny");
  });

  it("does every change in order, also when a slow one comes first", async () => {
    const slow = change(async (p) => {
      await new Promise((r) => setTimeout(r, 20));
      return { ...p, name: `${p.name} 1` };
    });
    const quick = change((p) => ({ ...p, name: `${p.name} 2` }));
    await Promise.all([slow, quick]);
    expect(text()).toBe("Preken 1 2");
  });

  it("is untouched when a change is refused, and goes on after it", async () => {
    await expect(change(() => Promise.reject(new Error("no")))).rejects.toThrow(
      "no",
    );
    expect(text()).toBe("Preken");
    expect(useProjectStore.getState().past).toHaveLength(0);
    await change(rename("to"));
    expect(text()).toBe("to");
  });

  it("makes typing in one line a single step", async () => {
    await change(rename("h"), "text:a");
    await change(rename("he"), "text:a");
    await change(rename("hei"), "text:a");
    await undo();
    expect(text()).toBe("Preken");
  });

  it("keeps lines that did not change as they are", async () => {
    const before = useProjectStore.getState().project!.captions[0];
    await change((p) => structuredClone({ ...p, name: "to" }));
    expect(useProjectStore.getState().project!.captions[0]).toBe(before);
  });

  it("is saved before another one is shown", async () => {
    await change(rename("to"));
    await open(project({ id: "p2" }));
    expect(saved.map((p) => p.name)).toEqual(["to"]);
  });

  it("is not saved when nothing has changed", async () => {
    await save();
    expect(saved).toHaveLength(0);
  });

  it("stays open when it cannot be saved", async () => {
    await change(rename("to"));
    failing = true;
    await expect(open(project({ id: "p2" }))).rejects.toMatchObject({
      code: "disk_full",
    });
    expect(text()).toBe("to");
    expect(useProjectStore.getState().saveError?.code).toBe("disk_full");
    failing = false;
    expect(await save()).toBe(true);
    expect(useProjectStore.getState().saveError).toBeNull();
  });
});
