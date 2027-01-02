/** A small project for tests. */
import type { Caption } from "./bindings/Caption";
import type { Project } from "./bindings/Project";
import type { Question } from "./bindings/Question";
import type { Word } from "./bindings/Word";

export function caption(
  id: string,
  start: number,
  end: number,
  text: string,
  marks: Record<number, Partial<Word>> = {},
): Caption {
  const words = text.split(" ");
  const step = (end - start) / words.length;
  return {
    id,
    start_ms: start,
    end_ms: end,
    words: words.map((w, i) => ({
      text: w,
      start_ms: start + i * step,
      end_ms: start + (i + 1) * step,
      confidence: 90,
      edited: false,
      locked: false,
      ...marks[i],
    })),
    speaker_id: "s1",
    style_id: null,
    notes: null,
    ai_generated: true,
    last_edited_at: 0,
  };
}

export const question = (id: string, o: Partial<Question> = {}): Question => ({
  id,
  kind: "word",
  place_ids: [`${id}:0`],
  speaker_id: null,
  text: "",
  options: [],
  score: 1,
  asked: true,
  status: { state: "open" },
  ...o,
});

export const project = (o: Partial<Project> = {}): Project =>
  ({
    id: "p1",
    name: "Preken",
    language: "no",
    captions: [],
    speakers: [{ id: "s1", display_name: "Taler 1", color_hex: "#CDB4FF" }],
    questions: [],
    translations: [],
    ...o,
  }) as unknown as Project;
