import { memo, useMemo, useState } from "react";
import {
  Bar,
  Button,
  Dialog,
  Dot,
  LangTag,
  Mark,
  Panel,
  Tag,
} from "@/components/ui";
import { attempt, download, go, startTranslation, useApp } from "@/lib/app";
import type { Project } from "@/lib/bindings/Project";
import type { Speaker } from "@/lib/bindings/Speaker";
import { clock, size } from "@/lib/format";
import { useLang, useT } from "@/lib/i18n";
import { api } from "@/lib/ipc";
import {
  captionText,
  speakerMark,
  speakerOf,
  translationOf,
  translationRows,
  UNKNOWN_COLOR,
  writeLine,
  type TranslationRow,
} from "@/lib/project";
import { change } from "@/lib/useProjectStore";
import { DownloadBar } from "../models/DownloadBar";

const LANGUAGES = ["no", "nn", "en"] as const;

export function TranslateView({ project }: { project: Project }) {
  const t = useT();
  const lang = useLang((s) => s.lang);
  const pack = useApp((s) => s.packs.find((p) => p.pack === "translation"));
  const downloading = useApp((s) => s.download);
  const working = useApp((s) => s.translating);
  const choices = LANGUAGES.filter((l) => l !== project.language);
  const [language, setLanguage] = useState<string>(
    () =>
      project.translations[0]?.language ??
      (choices.includes("en") ? "en" : choices[0]),
  );
  const [again, setAgain] = useState(false);
  const exists = !!translationOf(project, language);
  const rows = useMemo(
    () => translationRows(project, language),
    [project, language],
  );
  const rest = rows.filter((r) => r.status !== "translated");
  const name = (l: string) => t(l as "no").toLowerCase();

  if (pack && !pack.installed && !exists)
    return (
      <main className="mx-auto w-full max-w-3xl flex-1 px-8 py-16">
        <Panel
          icon="subs"
          tone="muted"
          title={t("translate")}
          text={t("needTranslator", { size: size(pack.download_bytes, lang) })}
        >
          {downloading ? (
            <DownloadBar />
          ) : (
            <Button
              kind="primary"
              onClick={() => void download(["translation"])}
            >
              {t("download")}
            </Button>
          )}
        </Panel>
      </main>
    );

  const mine = working?.projectId === project.id && working;
  const run = (ids: string[] | null) =>
    void startTranslation(project, language, ids);

  return (
    <main className="mx-auto flex w-full max-w-[1320px] flex-1 flex-col gap-6 p-8">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[32px] leading-tight font-bold">
            {t("translationTo", { lang: name(language) })}
          </h1>
          <p className="text-muted mt-2 max-w-2xl text-lg">
            {t("translationText")}
          </p>
        </div>
        <div className="flex flex-wrap items-end gap-3">
          <div
            role="group"
            aria-label={t("translateInto")}
            className="flex gap-2"
          >
            {choices.map((l) => (
              <button
                key={l}
                type="button"
                aria-pressed={l === language}
                disabled={!!working}
                onClick={() => setLanguage(l)}
                className={`rounded-box min-h-11 border px-4 font-semibold ${l === language ? "border-ink bg-ink text-ground" : "border-line hover:bg-raised"}`}
              >
                {t(l)}
              </button>
            ))}
          </div>
          {exists && rest.length === 0 && (
            <Button disabled={!!working} onClick={() => setAgain(true)}>
              {t("translateAgain")}
            </Button>
          )}
          {rest.length > 0 && (
            <Button
              kind="primary"
              disabled={!!working}
              onClick={() => run(exists ? rest.map((r) => r.caption.id) : null)}
            >
              {exists
                ? t("translateRest", { n: rest.length })
                : t("translateNow")}
            </Button>
          )}
          {exists && (
            <Button
              kind={rest.length ? "plain" : "primary"}
              onClick={() =>
                void go({ name: "project", id: project.id, step: "export" })
              }
            >
              {t("goToExport")}
            </Button>
          )}
        </div>
      </div>
      {mine && (
        <div className="rounded-box border-line bg-panel border p-4">
          <Bar value={mine.done / mine.total} label={t("translate")} />
          <div className="mt-3 flex flex-wrap items-center gap-3">
            <Dot icon="work" tone="work" />
            <p className="flex-1" role="status">
              {mine.done === 0
                ? t("startingModel")
                : t("translatingN", { n: mine.done, m: mine.total })}
              . <span className="text-muted">{t("queueWaits")}</span>
            </p>
            <Button onClick={() => void attempt(api.cancelTranslation)}>
              {t("cancel")}
            </Button>
          </div>
        </div>
      )}
      <div>
        <div className="border-line flex flex-wrap gap-x-6 border-b px-3 pb-2.5 font-semibold">
          <span className="text-muted w-28 flex-none font-normal">
            {t("start")}
          </span>
          <span className="flex flex-[1_1_300px] items-center gap-2.5">
            <LangTag language={project.language} />
            {t(project.language as "no")}
          </span>
          <span className="flex flex-[1_1_300px] items-center gap-2.5">
            <LangTag language={language} />
            {t(language as "no")}
          </span>
          <span className="text-muted w-40 flex-none font-normal">
            {t("status")}
          </span>
        </div>
        <ol>
          {rows.map((r) => (
            <Row
              key={r.caption.id}
              row={r}
              language={language}
              speaker={speakerOf(project, r.caption)}
            />
          ))}
        </ol>
      </div>
      {again && (
        <Dialog
          title={t("translateAgain")}
          action={t("translateAgain")}
          onNo={() => setAgain(false)}
          onYes={() => {
            setAgain(false);
            run(null);
          }}
        >
          {t("translateAgainText")}
        </Dialog>
      )}
    </main>
  );
}

const Row = memo(
  function Row({
    row: { caption: c, text, status },
    language,
    speaker,
  }: {
    row: TranslationRow;
    language: string;
    speaker: Speaker | undefined;
  }) {
    const t = useT();
    const [draft, setDraft] = useState<string | null>(null);
    const color = speaker?.color_hex ?? UNKNOWN_COLOR;

    const keep = () => {
      const typed = draft?.trim().replace(/\s+/g, " ");
      setDraft(null);
      if (typed === undefined || typed === text) return;
      void change((p) => writeLine(p, language, c.id, typed));
    };

    return (
      <li
        className={`border-line flex flex-wrap items-center gap-x-6 gap-y-1 border-b px-3 py-1.5 text-xl leading-snug [contain-intrinsic-size:auto_57px] [content-visibility:auto] ${status === "outdated" ? "bg-doubt/10" : ""}`}
      >
        <span className="text-muted flex w-28 flex-none items-center gap-3 text-base">
          <span className="w-14">{clock(c.start_ms)}</span>
          <Mark color={color}>{speakerMark(speaker)}</Mark>
        </span>
        <span className="flex-[1_1_300px]">{captionText(c)}</span>
        <span className="flex-[1_1_300px]">
          {status === "missing" ? (
            <span className="text-muted">–</span>
          ) : (
            <textarea
              rows={1}
              lang={language}
              aria-label={`${t(language as "no")}, ${clock(c.start_ms)}`}
              value={draft ?? text}
              onChange={(e) => setDraft(e.target.value)}
              onBlur={keep}
              className="rounded-box hover:border-line focus:border-edge focus:bg-ground field-sizing-content block w-full resize-none border border-transparent px-2.5 py-1.5"
            />
          )}
        </span>
        <span className="flex w-40 flex-none">
          <Tag
            icon={
              status === "translated"
                ? "check"
                : status === "outdated"
                  ? "question"
                  : "clock"
            }
            tone={
              status === "translated"
                ? "done"
                : status === "outdated"
                  ? "doubt"
                  : "muted"
            }
          >
            {t(status)}
          </Tag>
        </span>
      </li>
    );
  },
  (a, b) =>
    a.row.caption === b.row.caption &&
    a.row.text === b.row.text &&
    a.row.status === b.row.status &&
    a.language === b.language &&
    a.speaker === b.speaker,
);
