import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { useState } from "react";
import { Icon, type IconName } from "@/components/icons";
import {
  Bar,
  Button,
  Dialog,
  Dot,
  Field,
  fieldClass,
  Tag,
} from "@/components/ui";
import { attempt, exportFiles, go, useApp, useRecording } from "@/lib/app";
import type { ExportedFile } from "@/lib/bindings/ExportedFile";
import type { ExportFormat } from "@/lib/bindings/ExportFormat";
import type { ExportRequest } from "@/lib/bindings/ExportRequest";
import type { Project } from "@/lib/bindings/Project";
import { chooseFolder } from "@/lib/files";
import { folderOf, shortFolder } from "@/lib/format";
import { useT } from "@/lib/i18n";
import { api } from "@/lib/ipc";
import {
  captionText,
  openPlaces,
  tooFast,
  tooLong,
  translationRows,
} from "@/lib/project";

const FORMATS: { id: ExportFormat; icon: IconName }[] = [
  { id: "srt", icon: "subs" },
  { id: "mp4", icon: "video" },
  { id: "vtt", icon: "subs" },
  { id: "ass", icon: "subs" },
  { id: "docx", icon: "doc" },
  { id: "txt", icon: "doc" },
];
const ALL = "all";

export function Export({ project }: { project: Project }) {
  const t = useT();
  const recording = useRecording(project.id);
  const exporting = useApp((s) => s.exporting);
  const missing = useApp((s) => s.videoMissing);
  const hasPicture = project.video_width > 0 && !missing;
  const [chosen, setChosen] = useState<ExportFormat[]>(
    hasPicture ? ["srt", "mp4"] : ["srt"],
  );
  const [language, setLanguage] = useState(project.language);
  const [name, setName] = useState(project.name);
  const [folder, setFolder] = useState(folderOf(project.video_path));
  const [small, setSmall] = useState(false);
  const [saved, setSaved] = useState<ExportedFile[]>([]);
  const [inTheWay, setInTheWay] = useState<string[]>([]);

  const languages = [
    project.language,
    ...project.translations.map((x) => x.language),
  ];
  const wanted = language === ALL ? languages : [language];
  const n = chosen.length * wanted.length;
  const holes = wanted
    .filter((l) => l !== project.language)
    .map((l) => ({
      l,
      n: translationRows(project, l).filter((r) => !r.text).length,
    }))
    .filter((x) => x.n > 0);

  const places = openPlaces(project);
  const unsure = [...places.values()].filter((q) => q.asked).length;
  const fast = project.captions.filter((c) =>
    tooFast(c, project.language),
  ).length;
  const long = chosen.some((f) => f === "srt" || f === "vtt")
    ? wanted
        .flatMap((l) =>
          l === project.language
            ? project.captions.map(captionText)
            : translationRows(project, l).map((r) => r.text),
        )
        .filter(tooLong).length
    : 0;

  const request: ExportRequest = {
    folder,
    name: name.trim() || project.name,
    formats: FORMATS.map((f) => f.id).filter((f) => chosen.includes(f)),
    languages: wanted,
    small_video: small,
  };
  const make = async () => {
    setInTheWay([]);
    setSaved([]);
    setSaved((await exportFiles(project, request)) ?? []);
  };
  const begin = () =>
    void attempt(async () => {
      const files = await api.filesInTheWay(project, request);
      if (files.length) setInTheWay(files);
      else await make();
    });
  const sendTo = recording?.return_to;
  const srt = saved.find((f) => f.format === "srt");
  const mine = exporting?.projectId === project.id ? exporting : null;

  return (
    <main className="mx-auto flex w-full max-w-[1200px] flex-1 flex-col gap-6 p-8">
      <div>
        <h1 className="text-[32px] leading-tight font-bold">{t("export")}</h1>
        {(unsure > 0 || fast > 0 || long > 0) && (
          <div className="rounded-box border-doubt bg-doubt/10 mt-4 flex flex-wrap items-center gap-x-6 gap-y-2.5 border px-4 py-3 text-lg">
            {unsure > 0 && (
              <span className="inline-flex items-center gap-3">
                <Dot icon="question" tone="doubt" size={28} />
                {t("wordsUnsure", { n: unsure })}
              </span>
            )}
            {fast > 0 && (
              <span className="inline-flex items-center gap-3">
                <Dot icon="bang" tone="error" size={28} />
                {t("linesFast", { n: fast })}
              </span>
            )}
            {long > 0 && (
              <span className="inline-flex items-center gap-3">
                <Dot icon="bang" tone="error" size={28} />
                {t("linesLong", { n: long })}
              </span>
            )}
            <Button
              className="ml-auto"
              onClick={() =>
                void go({ name: "project", id: project.id, step: "fix" })
              }
            >
              {t("lookFirst")}
            </Button>
          </div>
        )}
      </div>
      <div className="flex flex-wrap gap-x-16 gap-y-8">
        <fieldset className="min-w-0 flex-[3_1_520px]" disabled={!!exporting}>
          <legend className="mb-3 text-lg font-semibold">
            {t("whatDoYouNeed")}
          </legend>
          {FORMATS.filter((f) => f.id !== "mp4" || hasPicture).map((f) => {
            const on = chosen.includes(f.id);
            return (
              <label
                key={f.id}
                className="border-line flex min-h-11 items-center gap-4.5 border-t py-3"
              >
                <input
                  type="checkbox"
                  checked={on}
                  onChange={() => {
                    setSaved([]);
                    setChosen(
                      on ? chosen.filter((x) => x !== f.id) : [...chosen, f.id],
                    );
                  }}
                />
                <span className="flex-1">
                  <span className="block text-[19px] font-semibold">
                    {t(`f_${f.id}`)}
                  </span>
                  <span className="text-muted">{t(`f_${f.id}_text`)}</span>
                </span>
                {saved.some((x) => x.format === f.id) && (
                  <Tag icon="check" tone="done">
                    {t("saved")}
                  </Tag>
                )}
                <span
                  className={`rounded-tag inline-flex min-h-[30px] w-[84px] items-center justify-center gap-2 text-[15px] font-bold uppercase ${on ? "bg-ink text-ground" : "bg-raised text-muted"}`}
                >
                  <Icon name={f.icon} />
                  {f.id}
                </span>
              </label>
            );
          })}
        </fieldset>
        <section className="flex min-w-0 flex-[2_1_340px] flex-col gap-5">
          <Field
            label={t("language")}
            help={holes
              .map((h) =>
                t("translationHoles", {
                  lang: t(h.l as "no").toLowerCase(),
                  n: h.n,
                }),
              )
              .join(" ")}
          >
            {(id) => (
              <select
                id={id}
                className={fieldClass}
                value={language}
                onChange={(e) => {
                  setSaved([]);
                  setLanguage(e.target.value);
                }}
              >
                {languages.map((l) => (
                  <option key={l} value={l}>
                    {t(l as "no")}
                  </option>
                ))}
                {languages.length > 1 && (
                  <option value={ALL}>{t("allLanguages")}</option>
                )}
              </select>
            )}
          </Field>
          <Field label={t("fileName")}>
            {(id) => (
              <input
                id={id}
                className={fieldClass}
                value={name}
                onChange={(e) => setName(e.target.value)}
              />
            )}
          </Field>
          <div>
            <div className="mb-1.5 font-semibold">{t("savedIn")}</div>
            <div className="flex flex-wrap items-center gap-3">
              <span title={folder} className="flex-[1_1_180px] wrap-anywhere">
                {shortFolder(folder)}
              </span>
              <Button
                onClick={() =>
                  void chooseFolder(folder).then((f) => f && setFolder(f))
                }
              >
                {t("changeFolder")}
              </Button>
            </div>
          </div>
          {chosen.includes("mp4") && (
            <Field label={t("videoQuality")} help={t("originalSafe")}>
              {(id) => (
                <select
                  id={id}
                  className={fieldClass}
                  value={small ? "small" : "same"}
                  onChange={(e) => setSmall(e.target.value === "small")}
                >
                  <option value="same">{t("likeOriginal")}</option>
                  <option value="small">{t("smaller")}</option>
                </select>
              )}
            </Field>
          )}
          {mine ? (
            <div>
              <Bar value={mine.now?.fraction ?? 0} label={t("export")} />
              <div className="mt-3 flex items-center gap-3">
                <Tag icon="work" tone="work">
                  {Math.floor((mine.now?.fraction ?? 0) * 100)} %
                </Tag>
                <span className="flex-1" role="status">
                  {mine.now &&
                    t("exporting", { x: mine.now.format.toUpperCase() })}
                </span>
                <Button onClick={() => void attempt(api.cancelExport)}>
                  {t("cancel")}
                </Button>
              </div>
            </div>
          ) : (
            <Button
              kind="primary"
              className="min-h-13 text-lg"
              disabled={n === 0 || !!exporting}
              onClick={begin}
            >
              {n === 0 ? t("chooseOne") : t("exportN", { n })}
            </Button>
          )}
          <div role="status">
            {saved.length > 0 && (
              <div className="flex flex-wrap items-center gap-3">
                <p className="text-done flex-1 font-semibold">
                  {t("savedN", { n: saved.length })}
                </p>
                <Button
                  onClick={() =>
                    void attempt(() => revealItemInDir(saved[0].path))
                  }
                >
                  {t("showInFolder")}
                </Button>
                {sendTo && srt && (
                  <Button
                    onClick={() =>
                      void attempt(() =>
                        api.sendBack(sendTo, srt.path, recording.source_path),
                      )
                    }
                  >
                    {t("sendBack", { x: appName(sendTo) })}
                  </Button>
                )}
              </div>
            )}
          </div>
        </section>
      </div>
      {inTheWay.length > 0 && (
        <Dialog
          title={t("replaceTitle")}
          action={t("replace")}
          danger
          onNo={() => setInTheWay([])}
          onYes={() => void make()}
        >
          <p>{t("replaceText")}</p>
          <ul className="text-ink mt-2">
            {inTheWay.map((f) => (
              <li key={f} className="wrap-anywhere">
                {f}
              </li>
            ))}
          </ul>
        </Dialog>
      )}
    </main>
  );
}

/** «sundayrec» → «SundayRec» */
const appName = (scheme: string) =>
  scheme.replace(/^sunday(.)/, (_, c: string) => `Sunday${c.toUpperCase()}`);
