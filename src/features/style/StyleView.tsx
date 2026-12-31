/** How the captions look. The picture is made by the same engine as the finished video. */
import { useQuery } from "@tanstack/react-query";
import { useEffect, useMemo, useState } from "react";
import { Button, Check, Choice, Mark } from "@/components/ui";
import { attempt, go } from "@/lib/app";
import type { Project } from "@/lib/bindings/Project";
import type { Style } from "@/lib/bindings/Style";
import { useT, type Key } from "@/lib/i18n";
import { api } from "@/lib/ipc";
import {
  captionText,
  speakerMark,
  speakerName,
  UNKNOWN_COLOR,
} from "@/lib/project";
import { useFrame } from "@/lib/queries";
import { SIZES, sizeOf, withLook, type Size } from "@/lib/looks";
import { change } from "@/lib/useProjectStore";

const ROWS = ["top", "middle", "bottom"] as const;
const COLUMNS = ["left", "center", "right"] as const;

export function StyleView({ project }: { project: Project }) {
  const t = useT();
  const looks = useQuery({ queryKey: ["looks"], queryFn: api.looks }).data;
  const [who, setWho] = useState<string | null>(null);
  const [saved, setSaved] = useState<Project | null>(null);
  const { default_style: style, export_config: config } = project;

  // A line that says a good deal shows the style best.
  const sample = useMemo(() => {
    const lines = project.captions.filter((c) => !who || c.speaker_id === who);
    const best = [...lines].sort(
      (a, b) => captionText(b).length - captionText(a).length,
    );
    return best[0];
  }, [project.captions, who]);
  const word = sample?.words[Math.floor(sample.words.length / 2)];
  const small = useSettled(
    useMemo<Project>(
      () => ({
        ...project,
        captions: sample ? [sample] : [],
        questions: [],
        translations: [],
      }),
      [project, sample],
    ),
  );
  const at = word ? Math.round((word.start_ms + word.end_ms) / 2) : 0;
  const frame = useFrame(small, at).data;

  if (!looks) return null;
  const look = looks.find((l) => l.id === style.id) ?? looks[0];
  const set = (s: Partial<Style>) =>
    void change((p) => ({
      ...p,
      default_style: { ...p.default_style, ...s },
    }));
  const setConfig = (c: Partial<typeof config>) =>
    void change((p) => ({
      ...p,
      export_config: { ...p.export_config, ...c },
    }));

  return (
    <main className="flex flex-1 flex-wrap">
      <div className="bg-video min-w-0 flex-[2_1_640px]">
        <div className="sticky top-[57px] flex max-h-[calc(100vh-57px)] items-center justify-center min-[1060px]:h-[calc(100vh-57px)]">
          {frame && (
            <img
              src={frame}
              alt={t("previewAlt")}
              className="max-h-full w-full object-contain"
            />
          )}
        </div>
      </div>
      <aside
        aria-label={t("style")}
        className="bg-panel flex flex-[1_1_360px] flex-col gap-5 p-8"
      >
        <h1 className="text-[26px] leading-tight font-bold">
          {t("styleTitle")}
        </h1>
        <Choice
          label={t("lookLabel")}
          className="grid grid-cols-2 gap-2"
          value={look.id}
          onChange={(id) => {
            const next = looks.find((l) => l.id === id);
            if (next)
              void change((p) => ({
                ...p,
                default_style: withLook(p.default_style, look, next),
              }));
          }}
          options={looks.map((l) => ({
            value: l.id,
            label: t(l.id.replace("look:", "look_") as Key),
          }))}
        />
        <Choice
          label={t("size")}
          className="grid grid-cols-3 gap-2"
          value={sizeOf(style, look)}
          onChange={(s) =>
            set({ font_size_px: Math.round(look.font_size_px * SIZES[s]) })
          }
          options={(Object.keys(SIZES) as Size[]).map((s) => ({
            value: s,
            label: t(s),
          }))}
        />
        <div role="group" aria-label={t("place")}>
          <div className="mb-2 font-semibold">{t("place")}</div>
          <div className="grid w-[210px] grid-cols-3 gap-1">
            {ROWS.flatMap((v) =>
              COLUMNS.map((h) => {
                const on = style.align_v === v && style.align_h === h;
                return (
                  <button
                    key={v + h}
                    type="button"
                    aria-pressed={on}
                    aria-label={`${t(`v_${v}`)} ${t(`h_${h}`)}`}
                    onClick={() =>
                      set({ align_v: v, align_h: h, anchor: v[0] + h[0] })
                    }
                    className={`rounded-box h-11 border ${on ? "border-ink bg-ink" : "border-line hover:bg-raised"}`}
                  />
                );
              }),
            )}
          </div>
        </div>
        <div>
          <Check
            checked={config.highlight_word}
            onChange={(on) => setConfig({ highlight_word: on })}
          >
            {t("highlightWord")}
          </Check>
          {project.speakers.length > 1 && (
            <Check
              checked={config.speaker_colors}
              onChange={(on) => setConfig({ speaker_colors: on })}
            >
              {t("speakerColors")}
            </Check>
          )}
        </div>
        {project.speakers.length > 1 && (
          <div role="group" aria-label={t("seeCaptionsOf")}>
            <div className="text-muted mb-2">{t("seeCaptionsOf")}</div>
            <div className="flex flex-wrap gap-2">
              {project.speakers.map((s) => {
                const color = s.color_hex ?? UNKNOWN_COLOR;
                const on = sample?.speaker_id === s.id;
                return (
                  <button
                    key={s.id}
                    type="button"
                    aria-pressed={on}
                    onClick={() => setWho(s.id)}
                    className={`rounded-box inline-flex min-h-11 items-center gap-2.5 border pr-3.5 pl-2 font-semibold ${on ? "border-ink bg-raised" : "border-line hover:bg-raised"}`}
                    style={{ color }}
                  >
                    <Mark color={color}>{speakerMark(s)}</Mark>
                    {speakerName(s, t)}
                  </button>
                );
              })}
            </div>
          </div>
        )}
        <div className="mt-auto flex flex-wrap gap-3">
          <Button
            kind="primary"
            onClick={() =>
              void go({ name: "project", id: project.id, step: "export" })
            }
          >
            {t("goToExport")}
          </Button>
          <Button
            onClick={() =>
              void attempt(async () => {
                await api.saveDefaultStyle(style, config);
                setSaved(project);
              })
            }
          >
            {t(
              saved?.default_style === style && saved.export_config === config
                ? "savedAsDefault"
                : "saveAsDefault",
            )}
          </Button>
        </div>
      </aside>
    </main>
  );
}

/** `value` once it has stood still for a moment, so quick clicks make one picture. */
function useSettled<V>(value: V): V {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    const timer = setTimeout(() => setSettled(value), 120);
    return () => clearTimeout(timer);
  }, [value]);
  return settled;
}
