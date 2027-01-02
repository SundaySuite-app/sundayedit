import type { Recording } from "@/lib/bindings/Recording";
import type { Key } from "@/lib/i18n";

const KNOWN = [
  "models_missing",
  "video_missing",
  "wrong_language",
  "disk_full",
  "no_speech",
] as const;

/** What to call the problem a recording stopped on. */
export function problem(r: Recording): { title: Key; text: Key } {
  const code = KNOWN.find((k) => k === r.error) ?? "other";
  return { title: `err_${code}`, text: `err_${code}_text` };
}
