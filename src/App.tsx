import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";
import { AppHeader, ProjectHeader } from "./components/Header";
import { Icon } from "./components/icons";
import { Button, Dot } from "./components/ui";
import { MissingVideo } from "./features/fix/MissingVideo";
import { Export } from "./features/export/Export";
import { Fix } from "./features/fix/Fix";
import { Welcome } from "./features/models/Welcome";
import { Ask } from "./features/questions/Ask";
import { Listening } from "./features/queue/Listening";
import { NewRecording } from "./features/queue/NewRecording";
import { Recordings } from "./features/queue/Recordings";
import { SettingsView } from "./features/settings/SettingsView";
import { UpdateNotice } from "./features/settings/Update";
import { StyleView } from "./features/style/StyleView";
import { TranslateView } from "./features/translate/TranslateView";
import { WordLists } from "./features/wordlists/WordLists";
import { addFiles, fail, finish, start, useApp, type View } from "./lib/app";
import { errorText } from "./lib/format";
import { useT } from "./lib/i18n";
import { redo, save, undo, useProjectStore } from "./lib/useProjectStore";

let starting: Promise<void> | null = null;

export function App() {
  const started = useApp((s) => s.started);
  const view = useApp((s) => s.view);
  const dropping = useWindow();

  useEffect(() => {
    starting ??= start();
    starting.catch(fail);
  }, []);

  // A new view starts at the top.
  const place = view.name + ("step" in view ? view.step : "");
  useEffect(() => {
    window.scrollTo(0, 0);
  }, [place]);

  return (
    <div className="flex min-h-full flex-col">
      {started && <Screen view={view} />}
      {dropping && <DropHere />}
      <Messages />
    </div>
  );
}

function Screen({ view }: { view: View }) {
  if (view.name === "project") return <ProjectScreen view={view} />;
  if (view.name === "welcome")
    return (
      <>
        <UpdateNotice />
        <Welcome />
      </>
    );
  return (
    <>
      <AppHeader view={view} />
      {view.name === "recordings" && <UpdateNotice />}
      {view.name === "recordings" && <Recordings />}
      {view.name === "new" && <NewRecording view={view} />}
      {view.name === "listening" && <Listening id={view.id} />}
      {view.name === "wordLists" && <WordLists />}
      {view.name === "settings" && <SettingsView />}
    </>
  );
}

function ProjectScreen({ view }: { view: View & { name: "project" } }) {
  const project = useProjectStore((s) => s.project);
  const missing = useApp((s) => s.videoMissing);
  const [without, setWithout] = useState(false);
  useUndoKeys();
  if (!project) return null;
  return (
    <>
      <ProjectHeader project={project} step={view.step} />
      {missing && !without ? (
        <MissingVideo project={project} onGoOn={() => setWithout(true)} />
      ) : (
        <>
          {view.step === "ask" && <Ask project={project} />}
          {view.step === "fix" && <Fix project={project} />}
          {view.step === "style" && <StyleView project={project} />}
          {view.step === "translate" && <TranslateView project={project} />}
          {view.step === "export" && <Export project={project} />}
        </>
      )}
    </>
  );
}

function useUndoKeys() {
  useEffect(() => {
    const press = (e: KeyboardEvent) => {
      const typing = (e.target as HTMLElement).closest?.(
        "input:not([type=checkbox]), textarea, dialog",
      );
      if (typing || !(e.metaKey || e.ctrlKey)) return;
      const key = e.key.toLowerCase();
      if (key === "z") void (e.shiftKey ? redo() : undo());
      else if (key === "y") void redo();
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", press);
    return () => window.removeEventListener("keydown", press);
  }, []);
}

/** Files dropped anywhere in the window, and saving before it closes. */
function useWindow(): boolean {
  const [dropping, setDropping] = useState(false);
  useEffect(() => {
    const stops = [
      getCurrentWebview().onDragDropEvent(({ payload: e }) => {
        setDropping(e.type === "enter" || e.type === "over");
        if (e.type === "drop") void addFiles(e.paths);
      }),
      getCurrentWindow().onCloseRequested(async (e) => {
        if (!(await finish())) e.preventDefault();
      }),
    ];
    return () => stops.forEach((s) => void s.then((f) => f()));
  }, []);
  return dropping;
}

function DropHere() {
  const t = useT();
  return (
    <div className="border-ink bg-ground/90 pointer-events-none fixed inset-0 z-30 m-4 flex items-center justify-center border-2 border-dashed text-3xl font-bold">
      {t("dropNow")}
    </div>
  );
}

function Messages() {
  const t = useT();
  const notice = useApp((s) => s.notice);
  const saveError = useProjectStore((s) => s.saveError);
  const close = () => useApp.setState({ notice: null });

  useEffect(() => {
    if (!notice || notice.bad) return;
    const timer = setTimeout(close, 12_000);
    return () => clearTimeout(timer);
  }, [notice]);

  return (
    <div
      role="status"
      className="fixed right-6 bottom-6 z-20 flex max-w-xl flex-col gap-3"
    >
      {saveError && (
        <div className="rounded-box border-error bg-panel flex items-center gap-4 border p-4">
          <Dot icon="bang" tone="error" size={28} />
          <p className="flex-1">
            {t("notSaved", { e: errorText(saveError, t) })}
          </p>
          <Button onClick={() => void save()}>{t("tryAgain")}</Button>
        </div>
      )}
      {notice && (
        <div
          className={`rounded-box bg-panel flex items-start gap-4 border p-4 ${notice.bad ? "border-error" : "border-done"}`}
        >
          <Dot
            icon={notice.bad ? "bang" : "check"}
            tone={notice.bad ? "error" : "done"}
            size={28}
          />
          <div className="selectable min-w-0 flex-1 pt-0.5 wrap-anywhere">
            <p className="font-semibold">{notice.title}</p>
            {notice.text && <p className="text-muted mt-1">{notice.text}</p>}
          </div>
          <button
            type="button"
            aria-label={t("close")}
            onClick={close}
            className="-m-2 inline-flex h-11 w-11 items-center justify-center"
          >
            <Icon name="cross" />
          </button>
        </div>
      )}
    </div>
  );
}
