/** Reading a project: which words are in doubt, who speaks, what is too fast. */
import type { Caption } from "./bindings/Caption";
import type { Project } from "./bindings/Project";
import type { Question } from "./bindings/Question";
import type { Speaker } from "./bindings/Speaker";
import type { Word } from "./bindings/Word";
import type { T } from "./i18n";

export const captionText = (c: Caption) => c.words.map((w) => w.text).join(" ");

/** Characters a second. More than this is too fast for most adults to read, and the usual
 * limit is a little higher for English than for Norwegian. */
const limit = (language: string) => (language === "en" ? 20 : 17);
export const tooFast = (c: Caption, language: string) =>
  speed(c) > limit(language);

export const speed = (c: Caption) =>
  Math.round(
    captionText(c).length / Math.max(0.001, (c.end_ms - c.start_ms) / 1000),
  );

/** The longest line in SRT and VTT, as in `services/export.rs`. */
const LINE_CHARS = 42;

/** The lines a text gets in SRT and VTT: two of about the same length. Mirrors `two_lines`
 * in `services/export.rs`, so the warning is about what is written. */
export function twoLines(text: string): string[] {
  const words = text.split(/\s+/).filter(Boolean);
  const chars = (s: string) => [...s].length;
  const n = chars(text);
  if (n <= LINE_CHARS || words.length < 2) return [words.join(" ")];
  let at = 1;
  let best = Infinity;
  let top = 0;
  for (let i = 1; i < words.length; i++) {
    top += chars(words[i - 1]) + (i > 1 ? 1 : 0);
    const bottom = Math.max(0, n - top - 1);
    const cost = Math.abs(top - bottom) * 2 + (top < bottom ? 1 : 0);
    if (cost < best) [at, best] = [i, cost];
  }
  return [words.slice(0, at).join(" "), words.slice(at).join(" ")];
}

/** Too long for two lines in a subtitle file. */
export const tooLong = (text: string) =>
  twoLines(text).some((line) => [...line].length > LINE_CHARS);

/** Place id → its question. One question can be about many places. */
export type Places = Map<string, Question>;

/** A word on its own, without the punctuation around it. */
export const bare = (s: string) =>
  s.replace(/^[^\p{L}\p{N}]+|[^\p{L}\p{N}]+$/gu, "") || s;

/** Every place still in doubt. */
export function openPlaces(p: Project): Places {
  const out: Places = new Map();
  for (const q of p.questions)
    if (q.status.state !== "answered")
      for (const id of q.place_ids) out.set(id, q);
  return out;
}

/** The question about this word, if it is one the user was meant to look at. */
export function doubtOf(w: Word, places: Places): Question | undefined {
  const q =
    (w.place_id && places.get(w.place_id)) ||
    (w.gap_id && places.get(w.gap_id));
  return q || undefined;
}

export const isUnsure = (c: Caption, places: Places) =>
  c.words.some((w) => doubtOf(w, places)?.asked);

/** The questions of the first `limit` (0 is all), most important first. */
export function round(p: Project, limit: number): Question[] {
  const asked = p.questions.filter((q) => q.asked);
  return limit ? asked.slice(0, limit) : asked;
}

/** Split a caption at a place: the words before, in and after it. */
export interface Shown {
  caption: Caption;
  before: string;
  doubt: string;
  after: string;
}

export function showPlace(p: Project, q: Question, n: number): Shown | null {
  const join = (w: Word[]) => w.map((x) => x.text).join(" ");
  if (q.speaker_id) {
    // The lines that say most are the easiest to know a voice by.
    const lines = p.captions
      .filter((c) => c.speaker_id === q.speaker_id)
      .sort((a, b) => captionText(b).length - captionText(a).length);
    const caption = lines[n % Math.max(1, Math.min(lines.length, 5))];
    if (!caption) return null;
    return { caption, before: "", doubt: "", after: captionText(caption) };
  }
  const id = q.place_ids[n % Math.max(1, q.place_ids.length)];
  const caption = p.captions.find((c) =>
    c.words.some((w) => w.place_id === id || w.gap_id === id),
  );
  if (!caption) return null;
  const w = caption.words;
  const gap = w.findIndex((x) => x.gap_id === id);
  if (gap >= 0)
    return {
      caption,
      before: join(w.slice(0, gap)),
      doubt: "…",
      after: join(w.slice(gap)),
    };
  const from = w.findIndex((x) => x.place_id === id);
  const to = w.findLastIndex((x) => x.place_id === id) + 1;
  return {
    caption,
    before: join(w.slice(0, from)),
    doubt: join(w.slice(from, to)),
    after: join(w.slice(to)),
  };
}

export const UNKNOWN_COLOR = "#f0f4f4";

export function speakerOf(p: Project, c: Caption): Speaker | undefined {
  return p.speakers.find((s) => s.id === c.speaker_id);
}

const NUMBERED = /^Taler (\d+)$/;

/** Voices without a name yet are called «Taler 1» in the file, in every language. */
export function speakerName(s: Speaker | undefined, t: T): string {
  const n = s && NUMBERED.exec(s.display_name)?.[1];
  return n ? t("speakerN", { n }) : (s?.display_name ?? "");
}

export const speakerMark = (s: Speaker | undefined) =>
  s ? (NUMBERED.exec(s.display_name)?.[1] ?? s.display_name[0]) : "–";

/** Index of the caption shown at `ms`, or the last one before it. */
export function captionAt(captions: Caption[], ms: number): number {
  let lo = 0;
  let hi = captions.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (captions[mid].start_ms <= ms) lo = mid + 1;
    else hi = mid;
  }
  return lo - 1;
}

export const translationOf = (p: Project, language: string) =>
  p.translations.find((x) => x.language === language);

export type LineStatus = "translated" | "outdated" | "missing";

export interface TranslationRow {
  caption: Caption;
  text: string;
  status: LineStatus;
}

export function translationRows(
  p: Project,
  language: string,
): TranslationRow[] {
  const lines = new Map(
    translationOf(p, language)?.lines.map((l) => [l.caption_id, l]),
  );
  return p.captions.map((caption) => {
    const l = lines.get(caption.id);
    return {
      caption,
      text: l?.text ?? "",
      status: !l
        ? "missing"
        : l.source === captionText(caption)
          ? "translated"
          : "outdated",
    };
  });
}

/** Before which word to split: where the cursor is, else as near the middle as possible. */
export function splitAt(c: Caption, cursor: number): number {
  const text = captionText(c);
  const goal = cursor > 0 && cursor < text.length ? cursor : text.length / 2;
  let best = 1;
  let at = 0;
  let nearest = Infinity;
  c.words.forEach((w, i) => {
    if (i > 0 && Math.abs(at - goal) < nearest) {
      nearest = Math.abs(at - goal);
      best = i;
    }
    at += w.text.length + 1;
  });
  return best;
}

/** A corrected line has been read, so it counts as up to date. */
export function writeLine(
  p: Project,
  language: string,
  captionId: string,
  text: string,
): Project {
  const caption = p.captions.find((c) => c.id === captionId);
  if (!caption) return p;
  return {
    ...p,
    translations: p.translations.map((x) =>
      x.language !== language
        ? x
        : {
            ...x,
            lines: x.lines.map((l) =>
              l.caption_id === captionId
                ? { ...l, text, source: captionText(caption) }
                : l,
            ),
          },
    ),
  };
}
