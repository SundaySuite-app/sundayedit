/** One short question at a time. The heart of the app. */
import { useEffect, useMemo, useRef, useState } from "react";
import { Icon, PlayIcon, type IconName } from "@/components/icons";
import { Stage } from "@/components/Stage";
import {
  Button,
  Check,
  Dot,
  Field,
  fieldClass,
  Mark,
  Panel,
} from "@/components/ui";
import { Wave } from "@/components/Wave";
import { attempt, go, useApp } from "@/lib/app";
import type { AnswerSource } from "@/lib/bindings/AnswerSource";
import type { Project } from "@/lib/bindings/Project";
import type { Question } from "@/lib/bindings/Question";
import type { QuestionKind } from "@/lib/bindings/QuestionKind";
import { clock } from "@/lib/format";
import { useT } from "@/lib/i18n";
import { api } from "@/lib/ipc";
import { playPart, seek, usePlayer } from "@/lib/player";
import {
  bare,
  round,
  showPlace,
  speakerMark,
  speakerName,
  speakerOf,
  UNKNOWN_COLOR,
  type Shown,
} from "@/lib/project";
import { refreshWordLists, useLoudness, useWordLists } from "@/lib/queries";
import { change, undo } from "@/lib/useProjectStore";

const ICON: Record<QuestionKind, IconName> = {
  word: "word",
  name: "person",
  number: "number",
  speaker: "person",
  unclear: "wave",
  missing: "wave",
  spelling: "word",
  filled: "wave",
};

/** What the last answers did, so each can be undone together with the word it remembered. */
type Given = { newTerm: string | null };

export function Ask({ project }: { project: Project }) {
  const perRound = useApp((s) => s.settings.first_round);
  // Rounds already finished stay finished when the user comes back.
  const [limit, setLimit] = useState(() => {
    if (!perRound) return 0;
    const all = round(project, 0);
    const done = all.filter((q) => q.status.state !== "open").length;
    const rounds = Math.max(1, Math.ceil(done / perRound));
    return rounds * perRound;
  });
  const [given, setGiven] = useState<Given[]>([]);
  const questions = round(project, limit);
  const now = questions.find((q) => q.status.state === "open");

  const back = () =>
    void attempt(async () => {
      const last = given[given.length - 1];
      if (!last) return;
      setGiven((g) => g.slice(0, -1));
      await undo();
      if (last.newTerm) {
        await api.deleteTerm(last.newTerm);
        await refreshWordLists();
      }
    });
  const onBack = given.length ? back : undefined;

  if (!now)
    return (
      <Finished
        project={project}
        questions={questions}
        onBack={onBack}
        onMore={(n) => setLimit(perRound ? limit + Math.max(n, 1) : 0)}
        perRound={perRound}
      />
    );
  return (
    <Card
      key={now.id}
      project={project}
      question={now}
      questions={questions}
      onGiven={(g) => setGiven((old) => [...old, g])}
      onBack={onBack}
    />
  );
}

function Card({
  project,
  question: q,
  questions,
  onGiven,
  onBack,
}: {
  project: Project;
  question: Question;
  questions: Question[];
  onGiven: (g: Given) => void;
  onBack?: () => void;
}) {
  const t = useT();
  const autoplay = useApp((s) => s.settings.autoplay);
  const playing = usePlayer((s) => s.playing);
  const [nth, setNth] = useState(0);
  const [own, setOwn] = useState("");
  const [remember, setRemember] = useState(true);
  const busy = useRef(false);
  const list = useWordLists().find((l) => l.id === project.word_list_id);

  const shown = showPlace(project, q, nth);
  const at = shown?.caption;
  const places =
    q.kind === "speaker"
      ? project.captions.filter((c) => c.speaker_id === q.speaker_id).length
      : q.place_ids.length;
  const canRemember =
    !!list && !["number", "unclear", "missing", "filled"].includes(q.kind);

  // Play the clip when the question comes up, and when moving to the next place.
  useEffect(() => {
    if (!at) return;
    if (autoplay || nth > 0) playPart(at.start_ms, at.end_ms);
    else seek(at.start_ms);
    // Only when the place changes, not when the text around it does.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [q.id, nth]);

  const give = (f: (p: Project) => Promise<Project>, text: string | null) => {
    // A second press before the first answer is in must not answer the next question.
    if (busy.current) return;
    busy.current = true;
    void attempt(async () => {
      try {
        await change(f);
        let newTerm: string | null = null;
        if (text && canRemember && remember && list) {
          const heard = q.kind === "speaker" ? "" : q.text;
          const term = await api.remember(list.id, text, heard);
          if (term && !list.terms.some((x) => x.id === term.id))
            newTerm = term.id;
          await refreshWordLists();
        }
        onGiven({ newTerm });
      } finally {
        busy.current = false;
      }
    });
  };
  const answer = (text: string) => give((p) => api.answer(p, q.id, text), text);
  const skip = () => give((p) => api.skip(p, q.id), null);

  const latest = useRef({ answer, at });
  useEffect(() => {
    latest.current = { answer, at };
  });
  useEffect(() => {
    const press = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement;
      if (e.metaKey || e.ctrlKey || e.altKey || e.repeat) return;
      if (el.closest?.("input:not([type=checkbox]), dialog")) return;
      const option = q.options[Number(e.key) - 1];
      const { answer, at } = latest.current;
      if (option) answer(option.text);
      else if (e.key === " " && !el.closest?.("button, input") && at)
        playPart(at.start_ms, at.end_ms);
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", press);
    return () => window.removeEventListener("keydown", press);
  }, [q]);

  const speaker = at && speakerOf(project, at);
  const color = speaker?.color_hex ?? UNKNOWN_COLOR;
  const nr = questions.indexOf(q) + 1;
  const answered = count(questions, "answered");
  const skipped = count(questions, "skipped");
  const ownLabel = ["name", "speaker"].includes(q.kind)
    ? q.kind === "speaker" && !q.options.length
      ? t("own_speaker")
      : t("own_name")
    : t("own_word");

  return (
    <main className="flex flex-1 flex-col">
      <Stage
        project={project}
        height="clamp(220px, 100vh - 480px, 560px)"
        color={color}
      >
        {shown && (
          <>
            {shown.before}{" "}
            {shown.doubt && (
              <span className="bg-doubt text-ground mx-0.5 px-1.5">
                {shown.doubt}
              </span>
            )}{" "}
            {shown.after}
          </>
        )}
      </Stage>
      <div className="bg-panel flex items-center gap-5 px-8">
        <Button
          className="w-[140px]"
          disabled={!at}
          onClick={() => at && playPart(at.start_ms, at.end_ms)}
        >
          <PlayIcon />
          {playing ? t("playing") : t("hearAgain")}
        </Button>
        <Clip project={project} question={q} shown={shown} color={color} />
        {at && (
          <div className="flex items-center gap-2.5">
            <Mark color={color} size={28}>
              {speakerMark(speaker)}
            </Mark>
            <span className="leading-tight">
              <span className="block font-semibold" style={{ color }}>
                {speaker ? speakerName(speaker, t) : t("unknownVoice")}
              </span>
              <span className="text-muted">{clock(at.start_ms)}</span>
            </span>
          </div>
        )}
      </div>
      <div className="mx-auto flex w-full max-w-[1320px] flex-1 flex-wrap gap-x-18 gap-y-7 px-8 pt-7 pb-8">
        <section aria-live="polite" className="min-w-0 flex-[2_1_560px]">
          <div className="mb-4.5 flex flex-wrap items-center gap-x-4 gap-y-2.5">
            <span className="rounded-tag bg-doubt text-ground inline-flex min-h-8 items-center gap-2 pr-2.5 pl-2 font-bold">
              <Icon name={ICON[q.kind]} size={18} />
              {t(`k_${q.kind}`)}
            </span>
            <h1 className="text-[30px] leading-tight font-bold">
              {t(`q_${q.kind}`)}
            </h1>
          </div>
          <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,300px),1fr))] gap-3">
            {q.options.map((o, i) => (
              <button
                key={o.text}
                type="button"
                onClick={() => answer(o.text)}
                className="border-line bg-raised hover:border-edge flex min-h-14 items-center gap-4 rounded-md border py-2 pr-4.5 pl-2.5 text-left text-xl leading-tight"
              >
                <span className="rounded-box bg-ground inline-flex h-9 w-9 flex-none items-center justify-center text-base font-semibold">
                  {i + 1}
                </span>
                <span className="min-w-0 flex-1 font-semibold wrap-anywhere">
                  {o.text || t("nothingSaid")}
                </span>
                <Source source={o.source} />
              </button>
            ))}
          </div>
          <form
            className="mt-4.5 flex flex-wrap items-end gap-3"
            onSubmit={(e) => {
              e.preventDefault();
              if (own.trim()) answer(own.trim());
            }}
          >
            <div className="flex-[1_1_260px]">
              <Field label={ownLabel} quiet>
                {(id) => (
                  <input
                    id={id}
                    value={own}
                    onChange={(e) => setOwn(e.target.value)}
                    autoComplete="off"
                    className={`${fieldClass} min-h-12 text-lg`}
                  />
                )}
              </Field>
            </div>
            <Button type="submit" className="min-h-12" disabled={!own.trim()}>
              {t("useThis")}
            </Button>
            <Button kind="quiet" className="min-h-12" onClick={skip}>
              {t("skip")}
            </Button>
          </form>
        </section>
        <aside className="min-w-0 flex-[1_1_280px]">
          <div className="mt-1 flex flex-wrap justify-between gap-x-3.5 gap-y-1.5 font-semibold">
            <p className="text-lg">
              {t("questionNofM", { n: nr, m: questions.length })}
            </p>
            <p className="flex gap-3.5">
              <span className="text-done">
                {t("nAnswered", { n: answered })}
              </span>
              {skipped > 0 && (
                <span className="text-doubt">
                  {t("nSkipped", { n: skipped })}
                </span>
              )}
            </p>
          </div>
          <div aria-hidden="true" className="mt-2.5 mb-5 flex gap-1">
            {questions.map((x) => (
              <div
                key={x.id}
                className={`h-2.5 flex-1 ${x === q ? "bg-ink" : x.status.state === "answered" ? "bg-done" : x.status.state === "skipped" ? "bg-doubt" : "bg-line"}`}
              />
            ))}
          </div>
          <div className="mb-3 flex items-center gap-3.5">
            <span className="rounded-tag border-doubt text-doubt min-w-11 flex-none border px-2 py-1 text-center text-xl leading-tight font-bold">
              {places}
            </span>
            <p>
              {t(q.kind === "speaker" ? "scopeLines" : "scopePlaces", {
                n: places,
              })}
            </p>
          </div>
          {places > 1 && (
            <Button className="mb-2" onClick={() => setNth(nth + 1)}>
              <PlayIcon />
              {t("nextPlace")}
            </Button>
          )}
          {canRemember && (
            <Check checked={remember} onChange={setRemember}>
              {t("rememberIn", { x: list.name })}
            </Check>
          )}
          {onBack && (
            <Button className="mt-3.5" onClick={onBack}>
              {t("undoAnswer")}
            </Button>
          )}
        </aside>
      </div>
    </main>
  );
}

const count = (qs: Question[], state: Question["status"]["state"]) =>
  qs.filter((q) => q.status.state === state).length;

function Source({ source }: { source: AnswerSource }) {
  const t = useT();
  const from = {
    word_list: { icon: "book", text: "sourceList" },
    topic: { icon: "doc", text: "sourceTopic" },
    heard: { icon: "wave", text: "sourceHeard" },
  } as const;
  const { icon, text } = from[source];
  return (
    <span
      className={`rounded-tag inline-flex flex-none items-center gap-1.5 py-0.5 pr-2 pl-1.5 text-[15px] font-semibold ${source === "word_list" ? "bg-done/17 text-done" : "bg-ink/12 text-ink"}`}
    >
      <Icon name={icon} />
      {t(text)}
    </span>
  );
}

/** The sound around the place, with the doubtful word marked and a line that follows along. */
function Clip({
  project,
  question,
  shown,
  color,
}: {
  project: Project;
  question: Question;
  shown: Shown | null;
  color: string;
}) {
  const loudness = useLoudness(project.id);
  const ms = usePlayer((s) => s.ms);
  const c = shown?.caption;
  const from = Math.max(0, (c?.start_ms ?? 0) - 1500);
  const to = Math.min(project.video_duration_ms, (c?.end_ms ?? 1) + 1500);
  const marks = useMemo(() => {
    const out: [number, number][] = [];
    for (const w of c?.words ?? []) {
      if (w.place_id && question.place_ids.includes(w.place_id))
        out.push([w.start_ms, w.end_ms]);
      if (w.gap_id && question.place_ids.includes(w.gap_id))
        out.push([w.start_ms - 200, w.start_ms]);
    }
    return out;
  }, [c, question.place_ids]);
  const head = ((ms - from) / (to - from)) * 100;
  return (
    <div className="relative min-w-0 flex-1">
      <Wave
        loudness={loudness}
        from={from}
        to={Math.max(to, from + 1)}
        height={68}
        marks={marks}
        color={color}
      />
      {head >= 0 && head <= 100 && (
        <div
          aria-hidden="true"
          className="bg-ink absolute inset-y-0 w-0.5"
          style={{ left: `${head}%` }}
        />
      )}
    </div>
  );
}

function Finished({
  project,
  questions,
  onBack,
  onMore,
  perRound,
}: {
  project: Project;
  questions: Question[];
  onBack?: () => void;
  onMore: (n: number) => void;
  perRound: number;
}) {
  const t = useT();
  const to = (step: "fix" | "style") =>
    void go({ name: "project", id: project.id, step });

  if (!questions.length)
    return (
      <main className="mx-auto w-full max-w-3xl flex-1 px-8 py-16">
        <Panel
          icon="check"
          tone="done"
          title={t("noQuestions")}
          text={t("noQuestionsText")}
        >
          <Button kind="primary" onClick={() => to("fix")}>
            {t("readThrough")}
          </Button>
          <Button onClick={() => to("style")}>{t("goToStyle")}</Button>
        </Panel>
      </main>
    );

  const left = count(questions, "skipped");
  const more = Math.min(
    round(project, 0).length - questions.length,
    perRound || Infinity,
  );
  const lines = (q: Question) => {
    const s = q.status;
    return s.state === "answered" && project.speakers.length
      ? project.captions.filter(
          (c) => speakerOf(project, c)?.display_name === s.answer,
        ).length
      : project.captions.filter((c) => c.speaker_id === q.speaker_id).length;
  };

  return (
    <main className="mx-auto flex w-full max-w-[1040px] flex-1 flex-col gap-6 px-8 py-14">
      <div>
        <h1 className="text-[34px] leading-tight font-bold">
          {left === 0
            ? t("allAnswered")
            : left === 1
              ? t("leftOne")
              : t("leftMany", { n: left })}
        </h1>
        <p className="text-muted mt-3 text-xl">
          {t(left ? "leftText" : "allText")}
        </p>
      </div>
      <ul>
        {questions.map((q) => {
          const s = q.status;
          const done = s.state === "answered";
          const n = q.kind === "speaker" ? lines(q) : q.place_ids.length;
          return (
            <li
              key={q.id}
              className="border-line flex flex-wrap items-baseline gap-x-6 gap-y-1 border-t py-3.5"
            >
              <span className="text-muted flex-[1_1_200px]">
                {q.kind === "speaker" ? t("unknownVoice") : bare(q.text) || "…"}
              </span>
              <span className="flex flex-[1_1_280px] items-center gap-3 text-xl font-semibold">
                <Dot
                  icon={done ? "check" : "question"}
                  tone={done ? "done" : "doubt"}
                  size={26}
                />
                <span className={done ? "" : "text-doubt"}>
                  {done ? s.answer || t("nothingSaid") : t("notAnswered")}
                </span>
              </span>
              <span className="text-muted flex-[0_1_200px]">
                {t(q.kind === "speaker" ? "nLines" : "nPlaces", { n })}
              </span>
            </li>
          );
        })}
      </ul>
      <div className="flex flex-wrap gap-3">
        <Button kind="primary" onClick={() => to("fix")}>
          {t("readThrough")}
        </Button>
        {more > 0 && (
          <Button onClick={() => onMore(more)}>
            {t("showMore", { n: more })}
          </Button>
        )}
        <Button onClick={() => to("style")}>{t("goToStyle")}</Button>
        {onBack && <Button onClick={onBack}>{t("undoAnswer")}</Button>}
      </div>
    </main>
  );
}
