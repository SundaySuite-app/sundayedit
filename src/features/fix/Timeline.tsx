/** The sound around the selected line, with every line as a block under it. */
import { useEffect, useMemo, useState } from "react";
import { Icon, PlayIcon } from "@/components/icons";
import { Dot } from "@/components/ui";
import { Wave } from "@/components/Wave";
import { attempt } from "@/lib/app";
import type { Caption } from "@/lib/bindings/Caption";
import type { Project } from "@/lib/bindings/Project";
import { clock, exactClock } from "@/lib/format";
import { useT } from "@/lib/i18n";
import { api } from "@/lib/ipc";
import { seek, toggle, usePlayer } from "@/lib/player";
import {
  captionText,
  doubtOf,
  isUnsure,
  speakerOf,
  tooFast,
  UNKNOWN_COLOR,
  type Places,
} from "@/lib/project";
import { useLoudness } from "@/lib/queries";
import { change } from "@/lib/useProjectStore";

const WINDOW_MS = 25_000;
const NUDGE_MS = 100;

export function Timeline({
  project,
  places,
  current,
  onSelect,
}: {
  project: Project;
  places: Places;
  current: Caption;
  onSelect: (c: Caption) => void;
}) {
  const t = useT();
  const loudness = useLoudness(project.id);
  const playing = usePlayer((s) => s.playing);
  const [from, setFrom] = useState(() => Math.max(0, current.start_ms - 6000));
  const to = from + WINDOW_MS;
  // Turn the page when the line is no longer in it, so the picture is still while you work.
  if (current.start_ms < from || current.end_ms > to)
    setFrom(Math.max(0, current.start_ms - 3000));

  const lines = useMemo(
    () => project.captions.filter((c) => c.end_ms > from && c.start_ms < to),
    [project.captions, from, to],
  );
  const marks = useMemo(
    () =>
      lines.flatMap((c) =>
        c.words
          .filter((w) => doubtOf(w, places)?.asked)
          .map((w): [number, number] => [w.start_ms, w.end_ms]),
      ),
    [lines, places],
  );
  const pct = (ms: number) => ((ms - from) / WINDOW_MS) * 100;
  const box = (a: number, b: number) => {
    const left = Math.max(0, pct(a));
    return { left: `${left}%`, width: `${Math.min(100, pct(b)) - left}%` };
  };

  return (
    <div className="border-line bg-panel flex items-center gap-5 border-y px-8 pt-2 pb-2.5">
      <button
        type="button"
        aria-label={t(playing ? "pause" : "play")}
        onClick={toggle}
        className="rounded-box bg-ink text-ground inline-flex h-12 w-12 flex-none items-center justify-center hover:bg-white"
      >
        {playing ? <Icon name="pause" /> : <PlayIcon />}
      </button>
      <div className="relative min-w-0 flex-1 overflow-hidden">
        <div aria-hidden="true" className="text-muted relative h-5 text-[13px]">
          {lines.map((c, i) => {
            const at = pct(c.start_ms);
            const before = lines[i - 1];
            const crowded = before && at - pct(before.start_ms) < 4;
            return (
              at >= 0 &&
              !crowded && (
                <span
                  key={c.id}
                  className="absolute"
                  style={{ left: `${at}%` }}
                >
                  {clock(c.start_ms)}
                </span>
              )
            );
          })}
        </div>
        <div
          className="relative"
          onClick={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            seek(from + ((e.clientX - r.left) / r.width) * WINDOW_MS);
          }}
        >
          <Wave
            loudness={loudness}
            from={from}
            to={to}
            height={54}
            marks={marks}
          />
          <Head from={from} />
        </div>
        <div className="relative mt-1 h-11">
          {lines.map((c) => (
            <button
              key={c.id}
              type="button"
              onClick={() => onSelect(c)}
              aria-label={t("goToLineAt", { t: clock(c.start_ms) })}
              className="rounded-tag absolute top-0 flex h-11 gap-1.5 overflow-hidden border-t-[5px] border-r-2 border-r-transparent bg-clip-padding pt-1 pr-1.5 pl-2 text-left text-sm leading-tight"
              style={{
                ...box(c.start_ms, c.end_ms),
                borderTopColor: colorOf(project, c),
                backgroundColor: `color-mix(in srgb, ${colorOf(project, c)} 20%, transparent)`,
              }}
            >
              <span className="min-w-0 flex-1 truncate">{captionText(c)}</span>
              {isUnsure(c, places) && (
                <Dot icon="question" tone="doubt" size={20} />
              )}
              {tooFast(c, project.language) && (
                <Dot icon="bang" tone="error" size={20} />
              )}
            </button>
          ))}
        </div>
        <div
          className="rounded-box border-ink pointer-events-none absolute top-4 -bottom-0 border-2"
          style={box(current.start_ms, current.end_ms)}
        >
          <Edge caption={current} side="start" />
          <Edge caption={current} side="end" />
        </div>
      </div>
    </div>
  );
}

const colorOf = (p: Project, c: Caption) =>
  speakerOf(p, c)?.color_hex ?? UNKNOWN_COLOR;

function Head({ from }: { from: number }) {
  const at = usePlayer((s) => ((s.ms - from) / WINDOW_MS) * 100);
  if (at < 0 || at > 100) return null;
  return (
    <div
      aria-hidden="true"
      className="bg-ink pointer-events-none absolute inset-y-0 w-0.5"
      style={{ left: `${at}%` }}
    />
  );
}

/** Drag, or use the arrow keys, to change when the line starts or ends. */
function Edge({
  caption: c,
  side,
}: {
  caption: Caption;
  side: "start" | "end";
}) {
  const t = useT();
  const ms = side === "start" ? c.start_ms : c.end_ms;
  const [drag, setDrag] = useState<{ x: number; perPx: number } | null>(null);
  const [moved, setMoved] = useState(0);

  const move = (to: number) => {
    const at = Math.round(Math.max(0, to));
    void attempt(() =>
      change(
        (p) =>
          side === "start"
            ? api.resize(p, c.id, at, c.end_ms)
            : api.resize(p, c.id, c.start_ms, at),
        `edge:${c.id}:${side}`,
      ),
    );
  };
  useEffect(() => setMoved(0), [ms]);

  return (
    <div
      role="slider"
      tabIndex={0}
      aria-label={t(side === "start" ? "startOfLine" : "endOfLine")}
      aria-valuenow={ms}
      aria-valuetext={exactClock(ms)}
      onKeyDown={(e) => {
        const step = { ArrowLeft: -NUDGE_MS, ArrowRight: NUDGE_MS }[e.key];
        if (!step) return;
        e.preventDefault();
        move(ms + step);
      }}
      onPointerDown={(e) => {
        const strip = e.currentTarget.parentElement!.parentElement!;
        e.currentTarget.setPointerCapture(e.pointerId);
        setDrag({ x: e.clientX, perPx: WINDOW_MS / strip.clientWidth });
      }}
      onPointerMove={(e) => drag && setMoved(e.clientX - drag.x)}
      onPointerUp={() => {
        if (drag && Math.abs(moved) > 2) move(ms + moved * drag.perPx);
        else setMoved(0);
        setDrag(null);
      }}
      className={`bg-ink pointer-events-auto absolute inset-y-0 w-2.5 cursor-ew-resize opacity-0 hover:opacity-60 focus-visible:opacity-100 ${drag ? "!opacity-100" : ""} ${side === "start" ? "left-0" : "right-0"}`}
      style={{ transform: `translateX(${moved}px)` }}
    />
  );
}
