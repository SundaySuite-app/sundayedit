export type Tone = "doubt" | "done" | "work" | "error" | "muted";

export const INK: Record<Tone, string> = {
  doubt: "text-doubt",
  done: "text-done",
  work: "text-work",
  error: "text-error",
  muted: "text-muted",
};
