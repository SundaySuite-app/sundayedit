import type { ReactNode } from "react";
import { go, useApp, useRecording, type StepName, type View } from "@/lib/app";
import type { Project } from "@/lib/bindings/Project";
import { useT } from "@/lib/i18n";
import { isUnsure, openPlaces, translationRows } from "@/lib/project";
import { useWordLists } from "@/lib/queries";
import { Count, Dot, LangTag } from "./ui";

function NavButton({
  on,
  current,
  onClick,
  children,
}: {
  on: boolean;
  current: "page" | "step";
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      aria-current={on ? current : undefined}
      onClick={onClick}
      className={`inline-flex min-h-11 items-center gap-2.5 px-4 ${on ? "bg-raised text-ink font-semibold shadow-[inset_0_-3px_0_var(--color-ink)]" : "text-muted hover:text-ink"}`}
    >
      {children}
    </button>
  );
}

export function AppHeader({ view }: { view: View }) {
  const t = useT();
  const waiting = useApp(
    (s) =>
      s.recordings.filter((r) => r.state === "ready" && r.open_questions > 0)
        .length,
  );
  const suggestions = useWordLists()
    .flatMap((l) => l.terms)
    .filter((x) => !x.confirmed).length;
  const inRecordings = ["recordings", "new", "listening"].includes(view.name);
  return (
    <header className="border-line bg-panel sticky top-0 z-10 flex flex-wrap items-center gap-x-8 gap-y-2 border-b px-8 py-1.5">
      <div className="text-lg font-bold">SundayEdit</div>
      <nav aria-label={t("mainMenu")} className="flex flex-wrap gap-0.5">
        <NavButton
          on={inRecordings}
          current="page"
          onClick={() => void go({ name: "recordings" })}
        >
          {t("recordings")}
          {waiting > 0 && <Count n={waiting} />}
        </NavButton>
        <NavButton
          on={view.name === "wordLists"}
          current="page"
          onClick={() => void go({ name: "wordLists" })}
        >
          {t("wordLists")}
          {suggestions > 0 && <Count n={suggestions} />}
        </NavButton>
        <NavButton
          on={view.name === "settings"}
          current="page"
          onClick={() => void go({ name: "settings" })}
        >
          {t("settings")}
        </NavButton>
      </nav>
    </header>
  );
}

const Ok = () => <Dot icon="check" tone="done" size={22} />;

export function ProjectHeader({
  project,
  step,
}: {
  project: Project;
  step: StepName;
}) {
  const t = useT();
  const recording = useRecording(project.id);
  const places = openPlaces(project);
  const open = project.questions.filter(
    (q) => q.asked && q.status.state === "open",
  ).length;
  const unsure = project.captions.filter((c) => isUnsure(c, places)).length;
  const todo = project.translations.flatMap((x) =>
    translationRows(project, x.language).filter(
      (r) => r.status !== "translated",
    ),
  ).length;
  // There is no translation program for Intel Macs.
  const canTranslate = useApp(
    (s) =>
      project.translations.length > 0 ||
      s.packs.some((p) => p.pack === "translation"),
  );
  const to = (s: StepName) => () =>
    void go({ name: "project", id: project.id, step: s });
  return (
    <header className="border-line bg-panel sticky top-0 z-10 flex flex-wrap items-center justify-between gap-x-6 gap-y-1 border-b px-8 py-1.5">
      <div className="flex min-w-0 flex-[1_1_300px] items-center gap-4">
        <button
          type="button"
          onClick={() => void go({ name: "recordings" })}
          className="text-muted hover:text-ink inline-flex min-h-11 items-center underline"
        >
          {t("recordings")}
        </button>
        <div className="truncate font-semibold">{project.name}</div>
        <LangTag language={project.language} />
      </div>
      <nav aria-label={t("steps")} className="flex flex-wrap gap-0.5">
        <NavButton on={step === "ask"} current="step" onClick={to("ask")}>
          {t("ask")}
          {open > 0 ? <Count n={open} /> : <Ok />}
        </NavButton>
        <NavButton on={step === "fix"} current="step" onClick={to("fix")}>
          {t("fix")}
          {unsure > 0 && <Count n={unsure} />}
        </NavButton>
        <NavButton on={step === "style"} current="step" onClick={to("style")}>
          {t("style")}
        </NavButton>
        <NavButton on={step === "export"} current="step" onClick={to("export")}>
          {t("export")}
          {!!recording?.exported.length && <Ok />}
        </NavButton>
      </nav>
      <div className="flex flex-[1_1_200px] justify-end">
        {canTranslate && (
          <NavButton
            on={step === "translate"}
            current="page"
            onClick={to("translate")}
          >
            {t("translate")}
            {todo > 0 ? (
              <Count n={todo} />
            ) : (
              project.translations.length > 0 && <Ok />
            )}
          </NavButton>
        )}
      </div>
    </header>
  );
}
