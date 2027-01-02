import type { Lang, T } from "./i18n";

const two = (n: number) => String(n).padStart(2, "0");

/** 1:04:32 or 14:32 */
export function clock(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(s / 3600);
  const rest = `${two(Math.floor(s / 60) % 60)}:${two(s % 60)}`;
  return h ? `${h}:${rest}` : rest;
}

/** 14:32.5, for setting where a line starts and ends */
export const exactClock = (ms: number) =>
  `${clock(ms)}.${Math.floor(Math.max(0, ms) / 100) % 10}`;

/** 1 t 12 min */
export function length(ms: number, lang: Lang): string {
  const min = Math.round(ms / 60_000);
  if (min < 1) return `${Math.max(1, Math.round(ms / 1000))} s`;
  const h = Math.floor(min / 60);
  const hour = lang === "no" ? "t" : "h";
  return h ? `${h} ${hour} ${min % 60} min` : `${min} min`;
}

/** 1,1 GB */
export function size(bytes: number, lang: Lang): string {
  const [n, unit] =
    bytes >= 1e9
      ? [(bytes / 1e9).toFixed(bytes >= 1e11 ? 0 : 1), "GB"]
      : [(bytes / 1e6).toFixed(0), "MB"];
  return `${lang === "no" ? n.replace(".", ",") : n} ${unit}`;
}

const NO = "null ett to tre fire fem seks sju åtte ni ti elleve tolv".split(
  " ",
);
const EN =
  "zero one two three four five six seven eight nine ten eleven twelve".split(
    " ",
  );

/** A number at the start of a sentence: words up to twelve. */
export function spelled(n: number, lang: Lang): string {
  const word = (lang === "no" ? NO : EN)[n];
  return word ? word[0].toUpperCase() + word.slice(1) : String(n);
}

export const fileName = (path: string) => path.split(/[/\\]/).pop() ?? path;

export const folderOf = (path: string) =>
  path.slice(0, Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\")));

/** The last two folders, which is what people recognise. */
export const shortFolder = (path: string) =>
  path.split(/[/\\]/).filter(Boolean).slice(-2).join(" / ");

/** What to say when something fails: a known problem by name, else the details. */
export function errorText(e: { code: string; message: string }, t: T): string {
  switch (e.code) {
    case "models_missing":
    case "video_missing":
    case "disk_full":
    case "no_speech":
    case "network":
    case "checksum":
    case "schema_too_new":
      return t(`err_${e.code}`);
    default:
      return `${t("err_other")}: ${e.message}`;
  }
}
