/** Read through and correct: picture and selected line, sound with the lines under, all lines. */
import {
  memo,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { Icon } from "@/components/icons";
import { Stage } from "@/components/Stage";
import {
  Button,
  Dialog,
  Dot,
  Field,
  fieldClass,
  Filter,
  Mark,
} from "@/components/ui";
import { attempt, say } from "@/lib/app";
import type { Caption } from "@/lib/bindings/Caption";
import type { Project } from "@/lib/bindings/Project";
import type { Question } from "@/lib/bindings/Question";
import type { Speaker } from "@/lib/bindings/Speaker";
import { clock, exactClock } from "@/lib/format";
import { useT } from "@/lib/i18n";
import { api } from "@/lib/ipc";
import { seek, toggle, usePlayer } from "@/lib/player";
import {
  captionAt,
  captionText,
  doubtOf,
  isUnsure,
  openPlaces,
  speakerMark,
  speakerName,
  speakerOf,
  speed,
  splitAt,
  tooFast,
  UNKNOWN_COLOR,
  type Places,
} from "@/lib/project";
import { change, undo, useProjectStore } from "@/lib/useProjectStore";
import { Timeline } from "./Timeline";

/** Windows with room for both the picture and some lines under it. */
const TALL = "(min-height: 760px)";
const STAYS =
  "[@media(min-height:760px)]:sticky [@media(min-height:760px)]:top-[57px]";

type Show = "all" | "unsure" | "fast";

export function Fix({ project }: { project: Project }) {
  const t = useT();
  const { captions } = project;
  const [selected, setSelected] = useState(
    () =>
      captions[Math.max(0, captionAt(captions, usePlayer.getState().ms))]?.id,
  );
  const [show, setShow] = useState<Show>("all");
  const places = useMemo(() => openPlaces(project), [project]);
  const index = Math.max(
    0,
    captions.findIndex((c) => c.id === selected),
  );
  const current: Caption | undefined = captions[index];

  const select = useCallback((c: Caption) => {
    setSelected(c.id);
    seek(c.start_ms);
  }, []);

  // While it plays, the selection follows, unless the user is writing in a line.
  useEffect(
    () =>
      usePlayer.subscribe((s) => {
        if (!s.playing || document.activeElement?.tagName === "TEXTAREA")
          return;
        const all = useProjectStore.getState().project?.captions ?? [];
        const c = all[captionAt(all, s.ms)];
        if (c) setSelected(c.id);
      }),
    [],
  );

  useEffect(() => {
    const press = (e: KeyboardEvent) => {
      const busy = (e.target as HTMLElement).closest?.(
        "input, textarea, select, button, dialog, [role=slider]",
      );
      if (busy || e.key !== " ") return;
      e.preventDefault();
      toggle();
    };
    window.addEventListener("keydown", press);
    return () => window.removeEventListener("keydown", press);
  }, []);

  if (!current) return <p className="text-muted p-8 text-lg">{t("noLines")}</p>;

  const speaker = speakerOf(project, current);
  const color = speaker?.color_hex ?? UNKNOWN_COLOR;
  const unsure = captions.filter((c) => isUnsure(c, places));
  const fast = captions.filter((c) => tooFast(c, project.language));
  const shown = show === "all" ? captions : show === "unsure" ? unsure : fast;

  return (
    <main
      className="flex flex-1 flex-col"
      style={{ ["--stage" as string]: "clamp(345px, 100vh - 528px, 560px)" }}
    >
      {/* The picture and the sound stay in sight while the user goes through the lines. */}
      <div className={`${STAYS} z-10 flex-none`}>
        <div className="bg-video flex flex-wrap">
          <div className="min-w-0 flex-[2_1_600px]">
            <Stage project={project} height="var(--stage)" color={color}>
              <Caption captions={captions} selected={current} />
            </Stage>
          </div>
          <Selected
            key={current.id}
            project={project}
            caption={current}
            nr={index + 1}
            next={captions[index + 1]}
            onSelect={select}
          />
        </div>
        <Timeline
          project={project}
          places={places}
          current={current}
          onSelect={select}
        />
      </div>
      <div className="mx-auto w-full max-w-[1376px] px-8 pt-4 pb-8">
        <div className="mb-3.5 flex flex-wrap items-end gap-3">
          <div
            role="group"
            aria-label={t("showLines")}
            className="flex flex-[1_1_380px] flex-wrap gap-2"
          >
            <Filter on={show === "all"} onClick={() => setShow("all")}>
              {t("allLines")}
            </Filter>
            <Filter
              on={show === "unsure"}
              onClick={() => setShow("unsure")}
              icon="question"
              tone="doubt"
              n={unsure.length}
            >
              {t("unsure")}
            </Filter>
            <Filter
              on={show === "fast"}
              onClick={() => setShow("fast")}
              icon="bang"
              tone="error"
              n={fast.length}
            >
              {t("fast")}
            </Filter>
          </div>
          <FindAndReplace onFound={select} />
        </div>
        <div className="border-line text-muted flex gap-5 border-b px-3 pb-2">
          <span className="flex w-60 flex-none gap-4">
            <span className="w-14">{t("start")}</span>
            <span>{t("speaker")}</span>
          </span>
          <span className="flex-1">{t("text")}</span>
          <span className="w-24 flex-none">{t("cpsShort")}</span>
        </div>
        {shown.length === 0 ? (
          <p className="flex items-center gap-3 px-3 py-4.5 text-lg">
            <Dot icon="check" tone="done" size={22} />
            {t("noLines")}
          </p>
        ) : (
          <ol>
            {shown.map((c) => (
              <Row
                key={c.id}
                caption={c}
                speaker={speakerOf(project, c)}
                doubts={doubtKey(c, places)}
                places={places}
                fast={tooFast(c, project.language)}
                on={c === current}
                onSelect={select}
              />
            ))}
          </ol>
        )}
        <p className="text-muted mt-4">{t("underlinedMeans")}</p>
      </div>
    </main>
  );
}

/** The caption at the time shown, or the selected one when it stands still between lines. */
function Caption({
  captions,
  selected,
}: {
  captions: Caption[];
  selected: Caption;
}) {
  const playing = usePlayer((s) => s.playing);
  const at = usePlayer((s) => {
    const c = captions[captionAt(captions, s.ms)];
    return c && s.ms < c.end_ms ? c : null;
  });
  const c = at ?? (playing ? null : selected);
  return c && captionText(c);
}

/** Which doubts a line shows, as text, so that its row is only drawn again when they change. */
const doubtKey = (c: Caption, places: Places) =>
  c.words
    .map((w) => {
      const q = doubtOf(w, places);
      return q ? `${q.id}${q.asked ? "!" : ""}` : "";
    })
    .join("|");

interface RowProps {
  caption: Caption;
  speaker: Speaker | undefined;
  doubts: string;
  places: Places;
  fast: boolean;
  on: boolean;
  onSelect: (c: Caption) => void;
}

const Row = memo(
  function Row({ caption: c, speaker, places, fast, on, onSelect }: RowProps) {
    const t = useT();
    const [open, setOpen] = useState<string | null>(null);
    const ref = useRef<HTMLLIElement>(null);
    const color = speaker?.color_hex ?? UNKNOWN_COLOR;
    const asked = open ? [...places.values()].find((q) => q.id === open) : null;

    // Keep the chosen line in sight, but never at the cost of the picture.
    useEffect(() => {
      if (on && matchMedia(TALL).matches)
        ref.current?.scrollIntoView({ block: "nearest" });
    }, [on]);

    return (
      <li
        ref={ref}
        className={`border-line flex scroll-mt-[calc(var(--stage)+207px)] flex-wrap items-center gap-x-5 border-b px-3 py-0.5 [contain-intrinsic-size:auto_49px] [content-visibility:auto] ${on ? "bg-raised" : ""}`}
      >
        <button
          type="button"
          onClick={() => onSelect(c)}
          aria-current={on || undefined}
          aria-label={t("goToLineAt", { t: clock(c.start_ms) })}
          className="text-muted flex min-h-11 w-60 flex-none items-center gap-4 text-left"
        >
          <span className="w-14">{clock(c.start_ms)}</span>
          <span
            className="flex min-w-0 items-center gap-2.5 font-semibold"
            style={{ color }}
          >
            <Mark color={color}>{speakerMark(speaker)}</Mark>
            <span className="truncate">{speakerName(speaker, t)}</span>
          </span>
        </button>
        <div
          onClick={() => onSelect(c)}
          className="min-w-0 flex-[1_1_300px] py-1.5 text-xl leading-snug"
        >
          <Words
            caption={c}
            places={places}
            open={open}
            onOpen={(q) => setOpen(open === q.id ? null : q.id)}
          />
        </div>
        <div className="w-24 flex-none">
          <Speed value={speed(c)} fast={fast} />
        </div>
        {asked && <Options question={asked} onDone={() => setOpen(null)} />}
      </li>
    );
  },
  (a, b) =>
    a.caption === b.caption &&
    a.on === b.on &&
    a.doubts === b.doubts &&
    a.speaker?.display_name === b.speaker?.display_name &&
    a.speaker?.color_hex === b.speaker?.color_hex &&
    a.onSelect === b.onSelect,
);

function Words({
  caption,
  places,
  open,
  onOpen,
}: {
  caption: Caption;
  places: Places;
  open: string | null;
  onOpen: (q: Question) => void;
}) {
  const out: ReactNode[] = [];
  const { words } = caption;
  for (let i = 0; i < words.length;) {
    const gap = words[i].gap_id;
    const missing = gap ? places.get(gap) : undefined;
    if (missing?.asked)
      out.push(
        <DoubtButton
          key={gap}
          open={open === missing.id}
          q={missing}
          onOpen={onOpen}
        >
          …
        </DoubtButton>,
        " ",
      );
    const place = words[i].place_id;
    const q = place ? places.get(place) : undefined;
    let end = i + 1;
    if (q) while (words[end]?.place_id === place) end++;
    const text = words
      .slice(i, end)
      .map((w) => w.text)
      .join(" ");
    if (q?.asked)
      out.push(
        <DoubtButton key={i} open={open === q.id} q={q} onOpen={onOpen}>
          {text}
        </DoubtButton>,
      );
    else if (q?.kind === "filled")
      out.push(
        <FilledButton key={i} open={open === q.id} q={q} onOpen={onOpen}>
          {text}
        </FilledButton>,
      );
    else if (q)
      out.push(
        <span
          key={i}
          className="decoration-doubt underline decoration-2 underline-offset-4"
        >
          {text}
        </span>,
      );
    else out.push(text);
    if (end < words.length) out.push(" ");
    i = end;
  }
  return out;
}

function DoubtButton({
  q,
  open,
  onOpen,
  children,
}: {
  q: Question;
  open: boolean;
  onOpen: (q: Question) => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      aria-expanded={open}
      onClick={(e) => {
        e.stopPropagation();
        onOpen(q);
      }}
      className="rounded-tag bg-doubt text-ground min-h-8 px-1.5 py-0.5 font-semibold"
    >
      {children}
    </button>
  );
}

/** Words put in from the second listener. A span, so a whole sentence wraps like text. */
function FilledButton({
  q,
  open,
  onOpen,
  children,
}: {
  q: Question;
  open: boolean;
  onOpen: (q: Question) => void;
  children: ReactNode;
}) {
  const t = useT();
  return (
    <span
      role="button"
      tabIndex={0}
      aria-expanded={open}
      title={t("filledIn")}
      onClick={(e) => {
        e.stopPropagation();
        onOpen(q);
      }}
      onKeyDown={(e) => {
        if (e.key !== "Enter" && e.key !== " ") return;
        e.preventDefault();
        onOpen(q);
      }}
      className={`decoration-doubt cursor-pointer underline decoration-dashed decoration-2 underline-offset-4 ${open ? "bg-raised" : ""}`}
    >
      {children}
    </span>
  );
}

function Options({
  question: q,
  onDone,
}: {
  question: Question;
  onDone: () => void;
}) {
  const t = useT();
  const pick = (text: string) =>
    void attempt(async () => {
      await change((p) => api.answer(p, q.id, text));
      onDone();
    });
  if (q.kind === "filled")
    return (
      <div className="flex flex-[1_1_100%] flex-wrap items-center gap-2 pt-1.5 pb-2.5 pl-[260px]">
        <span className="text-muted basis-full">{t("filledWhy")}</span>
        <Button className="bg-ground" onClick={() => pick(q.text)}>
          {t("keepAsIs")}
        </Button>
        <Button className="bg-ground" onClick={() => pick("")}>
          {t("takeOut")}
        </Button>
      </div>
    );
  return (
    <div className="flex flex-[1_1_100%] flex-wrap items-center gap-2 pt-1.5 pb-2.5 pl-[260px]">
      {q.options.map((o) => (
        <Button key={o.text} className="bg-ground" onClick={() => pick(o.text)}>
          {o.text || t("nothingSaid")}
        </Button>
      ))}
      {!q.options.some((o) => o.text === q.text) && (
        <Button className="bg-ground" onClick={() => pick(q.text)}>
          {t("keepAsIs")}
        </Button>
      )}
      {q.place_ids.length > 1 && (
        <span className="text-muted">
          {t("goesForAll", { n: q.place_ids.length })}
        </span>
      )}
    </div>
  );
}

function Speed({
  value,
  fast,
  strong,
}: {
  value: number;
  fast: boolean;
  strong?: boolean;
}) {
  return (
    <span
      className={`rounded-tag inline-flex min-h-7 items-center gap-1.5 py-0.5 pr-2 pl-1.5 text-[15px] font-bold ${fast ? "bg-error text-ground" : `text-done ${strong ? "bg-done/17" : ""}`}`}
    >
      <Icon name={fast ? "bang" : "check"} />
      {value}
    </span>
  );
}

const NEW = "new";
const RENAME = "rename";

function Selected({
  project,
  caption: c,
  nr,
  next,
  onSelect,
}: {
  project: Project;
  caption: Caption;
  nr: number;
  next: Caption | undefined;
  onSelect: (c: Caption) => void;
}) {
  const t = useT();
  const speaker = speakerOf(project, c);
  const color = speaker?.color_hex ?? UNKNOWN_COLOR;
  const cps = speed(c);
  const fast = tooFast(c, project.language);
  const [asking, setAsking] = useState<typeof NEW | typeof RENAME | null>(null);
  const [name, setName] = useState("");
  const area = useRef<HTMLTextAreaElement>(null);
  const run = (f: (p: Project) => Promise<Project>) =>
    void attempt(() => change(f));

  const split = () => {
    const el = area.current;
    const at = splitAt(c, el?.selectionStart ?? 0);
    void attempt(async () => {
      await change((p) => api.split(p, c.id, at));
    });
  };

  return (
    <aside
      aria-label={t("selectedLine")}
      className="bg-panel flex flex-[1_1_340px] flex-col gap-3 px-8 py-4"
    >
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-3">
          <Mark color={color}>{speakerMark(speaker)}</Mark>
          <h2 className="text-xl font-semibold">{t("lineN", { n: nr })}</h2>
        </div>
        <span className="text-muted">
          {exactClock(c.start_ms)} – {exactClock(c.end_ms)}
        </span>
      </div>
      <Field label={t("whoSpeaks")} quiet>
        {(id) => (
          <select
            id={id}
            className={`${fieldClass} font-semibold`}
            style={{ color }}
            value={speaker?.display_name ?? ""}
            onChange={(e) => {
              const v = e.target.value;
              if (v === NEW || v === RENAME) {
                setName("");
                setAsking(v);
              } else run((p) => api.setSpeaker(p, c.id, v));
            }}
          >
            <option value="">{t("nobody")}</option>
            {project.speakers.map((s) => (
              <option key={s.id} value={s.display_name}>
                {speakerName(s, t)}
              </option>
            ))}
            <option value={NEW}>{t("newPerson")}</option>
            {speaker && (
              <option value={RENAME}>
                {t("renameX", { x: speakerName(speaker, t) })}
              </option>
            )}
          </select>
        )}
      </Field>
      <TextField caption={c} area={area} />
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
        <span className="text-muted">{t("charsPerSecond")}</span>
        <Speed value={cps} fast={fast} strong />
        <span className={`font-semibold ${fast ? "text-error" : "text-done"}`}>
          {t(fast ? "tooFast" : "easyToRead")}
        </span>
      </div>
      <div className="flex flex-wrap gap-2">
        <Button
          className="!px-3.5"
          title={t("splitWhere")}
          disabled={c.words.length < 2}
          onClick={split}
        >
          {t("splitLine")}
        </Button>
        <Button
          className="!px-3.5"
          disabled={!next}
          onClick={() => next && run((p) => api.merge(p, [c.id, next.id]))}
        >
          {t("mergeNext")}
        </Button>
        <Button
          kind="danger"
          className="!px-3.5"
          onClick={() => {
            const to = next ?? project.captions[nr - 2];
            run((p) => api.deleteCaption(p, c.id));
            if (to) onSelect(to);
          }}
        >
          {t("delete")}
        </Button>
      </div>
      {asking && (
        <Dialog
          title={t("personName")}
          action={t("save")}
          onNo={() => setAsking(null)}
          onYes={() => {
            const to = name.trim();
            if (!to) return;
            setAsking(null);
            run((p) =>
              asking === RENAME && speaker
                ? api.renameSpeaker(p, speaker.id, to)
                : api.setSpeaker(p, c.id, to),
            );
          }}
        >
          <input
            aria-label={t("personName")}
            className={fieldClass}
            value={name}
            autoFocus
            onChange={(e) => setName(e.target.value)}
          />
        </Dialog>
      )}
    </aside>
  );
}

const SEND_AFTER_MS = 500;

/** The text of a line. What is typed goes in when the user stops for a moment or leaves. */
function TextField({
  caption: c,
  area,
}: {
  caption: Caption;
  area: React.RefObject<HTMLTextAreaElement | null>;
}) {
  const t = useT();
  const text = captionText(c);
  const [draft, setDraft] = useState<string | null>(null);
  const waiting = useRef<string | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);

  const send = useCallback(() => {
    clearTimeout(timer.current);
    const typed = waiting.current;
    waiting.current = null;
    if (!typed?.trim()) return;
    void attempt(() =>
      change((p) => api.setText(p, c.id, typed), `text:${c.id}`),
    );
  }, [c.id]);
  // Also when another line is selected before the pause is over.
  useEffect(() => send, [send]);

  return (
    <Field label={t("text")} quiet>
      {(id) => (
        <textarea
          id={id}
          ref={area}
          rows={2}
          className={`${fieldClass} block resize-none`}
          value={draft ?? text}
          onChange={(e) => {
            setDraft(e.target.value);
            waiting.current = e.target.value;
            clearTimeout(timer.current);
            timer.current = setTimeout(send, SEND_AFTER_MS);
          }}
          onBlur={() => {
            send();
            setDraft(null);
          }}
        />
      )}
    </Field>
  );
}

function FindAndReplace({ onFound }: { onFound: (c: Caption) => void }) {
  const t = useT();
  const canUndo = useProjectStore((s) => s.past.length > 0);
  const [query, setQuery] = useState("");
  const [to, setTo] = useState("");
  const last = useRef<string | null>(null);
  const options = {
    query,
    case_sensitive: false,
    whole_word: false,
    regex: false,
  };

  const next = () =>
    void attempt(async () => {
      const { project } = useProjectStore.getState();
      if (!project || !query) return;
      const hits = [
        ...new Set((await api.find(project, options)).map((m) => m.caption_id)),
      ];
      if (!hits.length) return say(t("noHits", { x: query }));
      const id = hits[(hits.indexOf(last.current ?? "") + 1) % hits.length];
      last.current = id;
      const c = project.captions.find((x) => x.id === id);
      if (c) onFound(c);
    });

  return (
    <form
      className="flex flex-wrap items-end gap-3"
      onSubmit={(e) => {
        e.preventDefault();
        next();
      }}
    >
      <div className="w-44">
        <Field label={t("find")} quiet>
          {(id) => (
            <input
              id={id}
              type="search"
              className={fieldClass}
              value={query}
              onChange={(e) => {
                last.current = null;
                setQuery(e.target.value);
              }}
            />
          )}
        </Field>
      </div>
      <div className="w-44">
        <Field label={t("replaceWith")} quiet>
          {(id) => (
            <input
              id={id}
              className={fieldClass}
              value={to}
              onChange={(e) => setTo(e.target.value)}
            />
          )}
        </Field>
      </div>
      <Button
        disabled={!query}
        onClick={() =>
          void attempt(() => change((p) => api.replace(p, options, to)))
        }
      >
        {t("replaceAll")}
      </Button>
      <Button disabled={!canUndo} onClick={() => void undo()}>
        {t("undo")}
      </Button>
    </form>
  );
}
