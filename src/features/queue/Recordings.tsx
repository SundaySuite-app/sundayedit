import { useState, type ReactNode } from "react";
import { Wave } from "@/components/Wave";
import { Icon, type IconName } from "@/components/icons";
import {
  Button,
  Dialog,
  Dot,
  Filter,
  LangTag,
  Panel,
  Tag,
} from "@/components/ui";
import { INK, type Tone } from "@/components/tone";
import { attempt, go, openRecording, overall, useApp } from "@/lib/app";
import type { Recording } from "@/lib/bindings/Recording";
import { chooseFiles } from "@/lib/files";
import { length, spelled } from "@/lib/format";
import { useLang, useT, type Key } from "@/lib/i18n";
import { api } from "@/lib/ipc";
import { problem } from "./problem";
import { useDoubtMarks, useLoudness } from "@/lib/queries";

type Group = "you" | "work" | "queue" | "done";

const GROUPS: { id: Group; title: Key; icon: IconName; tone: Tone }[] = [
  { id: "you", title: "filterYou", icon: "question", tone: "doubt" },
  { id: "work", title: "filterWork", icon: "work", tone: "work" },
  { id: "queue", title: "filterQueue", icon: "clock", tone: "muted" },
  { id: "done", title: "filterDone", icon: "check", tone: "done" },
];

function groupOf(r: Recording): Group {
  if (r.state === "failed") return "you";
  if (r.state === "ready") return r.open_questions > 0 ? "you" : "done";
  return r.state === "working" ? "work" : "queue";
}

export function Recordings() {
  const t = useT();
  const lang = useLang((s) => s.lang);
  const recordings = useApp((s) => s.recordings);
  const [only, setOnly] = useState<Group | null>(null);
  const [removing, setRemoving] = useState<Recording | null>(null);

  if (recordings.length === 0)
    return (
      <main className="mx-auto w-full max-w-3xl flex-1 px-8 py-16">
        <Panel
          icon="wave"
          tone="muted"
          title={t("emptyTitle")}
          text={t("emptyText")}
        >
          <Button kind="primary" onClick={() => void chooseFiles()}>
            {t("chooseFiles")}
          </Button>
        </Panel>
      </main>
    );

  const inGroup = (g: Group) => recordings.filter((r) => groupOf(r) === g);
  // Newest first, except the queue, which is in the order it will be done.
  const sorted = (g: Group) => {
    const rows = inGroup(g).sort((a, b) => a.created_at - b.created_at);
    return g === "queue" ? rows : rows.reverse();
  };
  const asking = inGroup("you").filter((r) => r.state === "ready").length;
  const title =
    asking === 0
      ? t("titleNone")
      : asking === 1
        ? t("titleOne")
        : t("titleMany", { n: spelled(asking, lang) });
  const waiting = sorted("queue").filter((r) => r.state === "waiting");

  return (
    <main className="mx-auto flex w-full max-w-[1360px] flex-1 flex-col gap-6 px-8 py-8">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <h1 className="text-[32px] leading-tight font-bold">{title}</h1>
        <Button onClick={() => void go({ name: "new" })}>
          {t("addRecordings")}
        </Button>
      </div>
      <div
        role="group"
        aria-label={t("showRecordings")}
        className="flex flex-wrap gap-2"
      >
        <Filter
          on={only === null}
          onClick={() => setOnly(null)}
          n={recordings.length}
        >
          {t("filterAll")}
        </Filter>
        {GROUPS.map((g) => (
          <Filter
            key={g.id}
            on={only === g.id}
            onClick={() => setOnly(g.id)}
            icon={g.icon}
            tone={g.tone}
            n={inGroup(g.id).length}
          >
            {t(g.title)}
          </Filter>
        ))}
      </div>
      {GROUPS.filter((g) =>
        only ? only === g.id : inGroup(g.id).length > 0,
      ).map((g) => (
        <section key={g.id} className="flex flex-wrap gap-x-6 gap-y-2">
          <h2
            className={`flex flex-[0_0_180px] gap-2.5 self-start pt-3.5 text-[17px] leading-6 font-semibold ${INK[g.tone]}`}
          >
            <Dot icon={g.icon} tone={g.tone} />
            {t(g.title)}
          </h2>
          {inGroup(g.id).length === 0 ? (
            <p className="text-muted pt-3.5">{t("nothingHere")}</p>
          ) : (
            <ul className="border-line flex-[1_1_640px] border-b">
              {sorted(g.id).map((r) => (
                <Row
                  key={r.id}
                  r={r}
                  nth={waiting.indexOf(r) + 1}
                  onRemove={() => setRemoving(r)}
                />
              ))}
            </ul>
          )}
        </section>
      ))}
      <p className="text-muted">{t("startHint")}</p>
      {removing && (
        <Dialog
          title={t("removeTitle", { x: removing.name })}
          action={t("remove")}
          danger
          onNo={() => setRemoving(null)}
          onYes={() => {
            setRemoving(null);
            void attempt(async () => {
              await api.removeRecording(removing.id);
              useApp.setState((s) => ({
                recordings: s.recordings.filter((x) => x.id !== removing.id),
              }));
            });
          }}
        >
          {t("removeText")}
        </Dialog>
      )}
    </main>
  );
}

function Row({
  r,
  nth,
  onRemove,
}: {
  r: Recording;
  nth: number;
  onRemove: () => void;
}) {
  const t = useT();
  const lang = useLang((s) => s.lang);
  const loudness = useLoudness(r.id);
  const marks = useDoubtMarks(r.id, r.open_questions);
  const act = action(r);
  return (
    <li className="border-line bg-panel flex flex-wrap items-center gap-x-6 gap-y-2.5 border-t px-4 py-3">
      <div className="min-w-0 flex-[1_1_230px]">
        <div className="text-lg font-semibold wrap-anywhere">{r.name}</div>
        <div className="text-muted mt-0.5 flex items-center gap-2">
          <LangTag language={r.language} />
          {length(r.duration_ms, lang)}
        </div>
      </div>
      <div className="flex-[2_1_300px]">
        <Wave
          loudness={loudness}
          from={0}
          to={Math.max(1, r.duration_ms)}
          height={40}
          marks={marks}
          done={r.state === "ready" ? 1 : overall(r)}
          color={
            r.state === "ready"
              ? r.open_questions > 0
                ? undefined
                : "--color-done"
              : "--color-work"
          }
        />
      </div>
      <div className="flex-[0_1_200px]">
        <Status r={r} nth={nth} />
      </div>
      <div className="flex flex-[0_0_176px] items-center justify-end gap-2">
        <Button
          kind={act.primary ? "primary" : "plain"}
          className="w-[120px] !px-2"
          onClick={act.run}
        >
          {t(act.label)}
        </Button>
        <button
          type="button"
          aria-label={t("removeX", { x: r.name })}
          title={t("remove")}
          onClick={onRemove}
          className="text-muted hover:text-error inline-flex h-11 w-11 items-center justify-center"
        >
          <Icon name="cross" />
        </button>
      </div>
    </li>
  );
}

function action(r: Recording): {
  label: Key;
  primary: boolean;
  run: () => void;
} {
  const show = () => void openRecording(r);
  switch (r.state) {
    case "ready":
      return r.open_questions > 0
        ? { label: "answer", primary: true, run: show }
        : { label: "open", primary: false, run: show };
    case "failed":
      return { label: "look", primary: true, run: show };
    case "working":
      return { label: "follow", primary: false, run: show };
    case "paused":
      return {
        label: "goOn",
        primary: true,
        run: () => void attempt(() => api.resume(r.id)),
      };
    case "waiting":
      return {
        label: "change",
        primary: false,
        run: () => void go({ name: "new", edit: r }),
      };
  }
}

const STEP: Record<Recording["step"], Key> = {
  prepare: "stepFirst",
  first: "stepFirst",
  second: "stepSecond",
  speakers: "stepSpeakers",
  questions: "stepQuestions",
};

function Status({ r, nth }: { r: Recording; nth: number }) {
  const t = useT();
  const under = (text: ReactNode) => (
    <div className="text-muted mt-1">{text}</div>
  );
  switch (r.state) {
    case "ready":
      if (r.open_questions > 0)
        return (
          <Tag icon="question" tone="doubt" solid>
            {t("nQuestions", { n: r.open_questions })}
          </Tag>
        );
      return r.exported.length ? (
        <>
          <Tag icon="check" tone="done">
            {t("exported")}
          </Tag>
          {under(r.exported.map((f) => f.toUpperCase()).join(", "))}
        </>
      ) : (
        <Tag icon="check" tone="done">
          {t("ready")}
        </Tag>
      );
    case "failed":
      return (
        <>
          <Tag icon="bang" tone="error">
            {t("stopped")}
          </Tag>
          {under(
            t(problem(r).title, { lang: t(r.language as "no").toLowerCase() }),
          )}
        </>
      );
    case "working":
      return (
        <>
          <Tag icon="work" tone="work">
            {Math.floor(overall(r) * 100)} %
          </Tag>
          {under(t(STEP[r.step]))}
        </>
      );
    case "paused":
      return (
        <Tag icon="pause" tone="muted">
          {t("paused")}
        </Tag>
      );
    case "waiting":
      return (
        <Tag icon="clock" tone="muted">
          {nth <= 1 ? t("queueNext") : t("queueNth", { n: nth })}
        </Tag>
      );
  }
}
