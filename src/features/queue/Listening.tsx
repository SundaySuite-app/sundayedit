import type { ReactNode } from "react";
import { Icon } from "@/components/icons";
import { Button, Dot, Panel, Tag } from "@/components/ui";
import { Wave } from "@/components/Wave";
import {
  attempt,
  go,
  minutesLeft,
  openRecording,
  upsert,
  useApp,
  useRecording,
} from "@/lib/app";
import type { Recording } from "@/lib/bindings/Recording";
import type { Step } from "@/lib/bindings/Step";
import { chooseVideo } from "@/lib/files";
import { clock, fileName } from "@/lib/format";
import { useT, type Key } from "@/lib/i18n";
import { api } from "@/lib/ipc";
import { useLoudness } from "@/lib/queries";
import { problem } from "./problem";

const ORDER: Step[] = ["prepare", "first", "second", "speakers", "questions"];

const STEPS: { step: Step; title: Key; text: Key }[] = [
  { step: "first", title: "stepFirst", text: "stepFirstText" },
  { step: "second", title: "stepSecond", text: "stepSecondText" },
  { step: "speakers", title: "stepSpeakers", text: "stepSpeakersText" },
  { step: "questions", title: "stepQuestions", text: "stepQuestionsText" },
];

/** How far one step has come: 0 not begun, 1 finished. */
function progressOf(r: Recording, step: Step): number {
  if (r.state === "ready") return 1;
  const at = ORDER.indexOf(r.step);
  const i = ORDER.indexOf(step);
  return i < at ? 1 : i === at ? r.progress : 0;
}

export function Listening({ id }: { id: string }) {
  const r = useRecording(id);
  if (!r) return null;
  return r.state === "failed" ? <Failed r={r} /> : <Working r={r} />;
}

function Working({ r }: { r: Recording }) {
  const t = useT();
  const loudness = useLoudness(r.id);
  const text = useApp((s) => s.texts[r.id]);
  const left = minutesLeft(r);
  const now =
    r.state === "paused"
      ? t("isPaused")
      : r.state === "waiting"
        ? t("isWaiting")
        : r.state === "ready"
          ? t("ready")
          : left === undefined
            ? t("listening")
            : left < 1
              ? t("minuteLeft")
              : t("minutesLeft", { n: Math.round(left) });

  const strip = (title: Key, step: Step) => {
    const p = progressOf(r, step);
    return (
      <div className="flex items-center gap-6">
        <div className="flex-[0_0_150px]">
          <div className="mb-1 font-semibold">{t(title)}</div>
          {p === 1 ? (
            <Tag icon="check" tone="done">
              {t("done")}
            </Tag>
          ) : p > 0 ? (
            <Tag icon="work" tone="work">
              {Math.floor(p * 100)} %
            </Tag>
          ) : (
            <Tag icon="clock" tone="muted">
              {t("waiting")}
            </Tag>
          )}
        </div>
        <div className="min-w-0 flex-1">
          <Wave
            loudness={loudness}
            from={0}
            to={Math.max(1, r.duration_ms)}
            height={46}
            done={p}
            color={p === 1 ? "--color-done" : "--color-work"}
          />
        </div>
      </div>
    );
  };

  return (
    <main className="mx-auto flex w-full max-w-[1320px] flex-1 flex-col gap-6 p-8">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[32px] leading-tight font-bold">{r.name}</h1>
          <p className="text-muted mt-2 text-lg" role="status">
            {now}
          </p>
        </div>
        <div className="flex gap-3">
          {r.state === "paused" && (
            <Button onClick={() => void attempt(() => api.resume(r.id))}>
              {t("goOn")}
            </Button>
          )}
          {(r.state === "working" || r.state === "waiting") && (
            <Button
              onClick={() =>
                void attempt(async () => upsert(await api.pause(r.id)))
              }
            >
              {t("pause")}
            </Button>
          )}
          {r.state === "ready" ? (
            <Button kind="primary" onClick={() => void openRecording(r)}>
              {r.open_questions > 0
                ? t("nQuestions", { n: r.open_questions })
                : t("open")}
            </Button>
          ) : (
            <Button
              kind="primary"
              onClick={() => void go({ name: "recordings" })}
            >
              {t("backToRecordings")}
            </Button>
          )}
        </div>
      </div>
      <div className="rounded-box border-line bg-panel flex flex-col gap-2.5 border px-4 pt-3.5 pb-2.5">
        {strip("firstListening", "first")}
        {strip("secondListening", "second")}
        <div className="text-muted flex justify-between pl-[174px]">
          <span>{clock(0)}</span>
          <span>{clock(r.duration_ms)}</span>
        </div>
      </div>
      <div className="flex flex-wrap gap-x-18 gap-y-6">
        <section className="flex-[1_1_320px]">
          <h2 className="mb-1.5 text-lg font-semibold">{t("whatHappens")}</h2>
          <ol>
            {STEPS.map((s) => (
              <StepRow
                key={s.step}
                p={progressOf(r, s.step)}
                now={r.state === "working" && isNow(r, s.step)}
                title={t(s.title)}
              >
                {t(s.text)}
              </StepRow>
            ))}
          </ol>
        </section>
        <section className="min-w-0 flex-[2_1_560px]">
          <h2 className="mb-4 text-lg font-semibold">{t("textSoFar")}</h2>
          <TextSoFar text={text} />
        </section>
      </div>
    </main>
  );
}

const isNow = (r: Recording, step: Step) =>
  r.step === step || (r.step === "prepare" && step === "first");

function StepRow({
  p,
  now,
  title,
  children,
}: {
  p: number;
  now: boolean;
  title: string;
  children: ReactNode;
}) {
  const ink = p === 1 ? "text-done" : now ? "text-work" : "text-muted";
  return (
    <li className="flex gap-4 py-3.5">
      <span className={`mt-0.5 ${ink}`}>
        <Icon size={22} name={p === 1 ? "check" : now ? "work" : "clock"} />
      </span>
      <div>
        <div className={`text-[19px] ${now ? "font-semibold" : ""} ${ink}`}>
          {title}
          {now && p > 0 && p < 1 && `, ${Math.floor(p * 100)} %`}
        </div>
        <div className="text-muted">{children}</div>
      </div>
    </li>
  );
}

/** The last few sentences, so there is something to see without a wall of text. */
function TextSoFar({ text }: { text: string | undefined }) {
  const t = useT();
  if (!text) return <p className="text-muted">{t("textComes")}</p>;
  const sentences = text.match(/[^.!?]+[.!?]*\s*/g) ?? [text];
  return (
    <div className="selectable flex max-w-3xl flex-col gap-2 text-xl leading-8">
      {sentences.slice(-8).map((s, i) => (
        <p key={sentences.length - 8 + i}>{s.trim()}</p>
      ))}
    </div>
  );
}

function Failed({ r }: { r: Recording }) {
  const t = useT();
  const { title, text } = problem(r);
  const langName = (l: string) => t(l as "no").toLowerCase();
  const other = r.language === "en" ? "no" : "en";
  const again = (language: string | null = null, same = false) =>
    void attempt(async () => upsert(await api.resume(r.id, language, same)));
  const wrong = r.error === "wrong_language";

  return (
    <main className="mx-auto w-full max-w-3xl flex-1 px-8 py-16">
      <p className="mb-4 flex items-center gap-3 text-lg font-semibold">
        <Dot icon={r.has_video ? "video" : "wave"} tone="muted" />
        {r.name}
      </p>
      <Panel
        icon={wrong ? "question" : "bang"}
        tone={wrong ? "doubt" : "error"}
        title={t(title, { lang: langName(r.language) })}
        text={
          <>
            <p>{t(text, { file: fileName(r.source_path) })}</p>
            {title === "err_other" && (
              <div className="selectable mt-3 text-base wrap-anywhere">
                <p>{r.error}</p>
                {r.error_detail && <p>{r.error_detail}</p>}
              </div>
            )}
          </>
        }
      >
        {wrong ? (
          <>
            <Button kind="primary" onClick={() => again(other)}>
              {t("switchTo", { lang: langName(other) })}
            </Button>
            <Button onClick={() => again(null, true)}>
              {t("keepLanguage", { lang: langName(r.language) })}
            </Button>
          </>
        ) : r.error === "models_missing" ? (
          <Button kind="primary" onClick={() => void go({ name: "settings" })}>
            {t("goToSettings")}
          </Button>
        ) : r.error === "video_missing" ? (
          <Button
            kind="primary"
            onClick={() =>
              void attempt(async () => {
                const path = await chooseVideo();
                if (path) upsert(await api.relinkRecording(r.id, path));
              })
            }
          >
            {t("findFile")}
          </Button>
        ) : (
          <Button kind="primary" onClick={() => again()}>
            {t("tryAgain")}
          </Button>
        )}
        <Button onClick={() => void go({ name: "recordings" })}>
          {t("backToRecordings")}
        </Button>
      </Panel>
    </main>
  );
}
