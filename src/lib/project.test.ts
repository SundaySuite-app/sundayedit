import { describe, expect, it } from "vitest";
import { t } from "./i18n";
import {
  bare,
  captionAt,
  isUnsure,
  openPlaces,
  round,
  showPlace,
  speakerMark,
  speakerName,
  speed,
  tooFast,
  tooLong,
  twoLines,
  splitAt,
  translationRows,
  writeLine,
} from "./project";
import { caption, project, question } from "./testProject";

describe("places in doubt", () => {
  const p = project({
    captions: [
      caption("a", 0, 2000, "Paulus kaller det ny testa mente her", {
        3: { place_id: "q1:0" },
        4: { place_id: "q1:0" },
        5: { place_id: "q1:0" },
      }),
      caption("b", 2000, 4000, "Takk for det", { 1: { gap_id: "q2:0" } }),
      caption("c", 4000, 6000, "litt usikker", { 0: { place_id: "q3:0" } }),
    ],
    questions: [
      question("q1"),
      question("q2", { kind: "missing" }),
      question("q3", { asked: false }),
    ],
  });

  it("shows the words before, in and after", () => {
    expect(showPlace(p, p.questions[0], 0)).toMatchObject({
      before: "Paulus kaller det",
      doubt: "ny testa mente",
      after: "her",
    });
    expect(showPlace(p, p.questions[1], 0)).toMatchObject({
      before: "Takk",
      doubt: "…",
      after: "for det",
    });
  });

  it("is nothing when the words are gone", () => {
    expect(showPlace(p, question("gone"), 0)).toBeNull();
    expect(showPlace(p, question("x", { speaker_id: "nobody" }), 3)).toBeNull();
  });

  it("counts a line as unsure only when the user was meant to look at it", () => {
    const places = openPlaces(p);
    expect(p.captions.map((c) => isUnsure(c, places))).toEqual([
      true,
      true,
      false,
    ]);
  });

  it("stays while skipped and goes when answered", () => {
    const with_ = (status: (typeof p.questions)[0]["status"]) =>
      openPlaces({ ...p, questions: [{ ...p.questions[0], status }] }).size;
    expect(with_({ state: "skipped" })).toBe(1);
    expect(with_({ state: "answered", answer: "x" })).toBe(0);
  });

  it("asks a limited number first", () => {
    expect(round(p, 1).map((q) => q.id)).toEqual(["q1"]);
    expect(round(p, 0).map((q) => q.id)).toEqual(["q1", "q2"]);
  });
});

describe("lines", () => {
  it("measures how fast a line must be read", () => {
    const c = caption("a", 0, 1000, "tjue tegn er for mye");
    expect(speed(c)).toBe(20);
    expect([tooFast(c, "no"), tooFast(c, "en")]).toEqual([true, false]);
  });

  it("finds the line at a time", () => {
    const c = [caption("a", 1000, 2000, "a"), caption("b", 3000, 4000, "b")];
    expect([0, 1000, 2500, 3000, 9000].map((ms) => captionAt(c, ms))).toEqual([
      -1, 0, 0, 1, 1,
    ]);
  });

  it("splits at the cursor, else near the middle, and never makes an empty line", () => {
    const c = caption("a", 0, 1000, "Takk for det, jeg vil begynne");
    expect(splitAt(c, 14)).toBe(3);
    expect(splitAt(c, 0)).toBe(3);
    expect(splitAt(c, 1)).toBe(1);
    expect(splitAt(caption("b", 0, 1000, "to ord"), 6)).toBe(1);
  });

  it("strips punctuation around a word", () => {
    expect(bare("«Kerygma»,")).toBe("Kerygma");
    expect(bare("…")).toBe("…");
  });
});

it("names voices in the language of the menus", () => {
  const s = { id: "s", display_name: "Taler 2", color_hex: null };
  const en = (_: string, v?: Record<string, unknown>) => `Speaker ${v?.n}`;
  expect(speakerName(s, t)).toBe("Taler 2");
  expect(speakerName(s, en as typeof t)).toBe("Speaker 2");
  expect(speakerMark(s)).toBe("2");
  expect(speakerMark({ ...s, display_name: "Ingrid" })).toBe("I");
  expect(speakerMark(undefined)).toBe("–");
});

describe("translation", () => {
  const line = (caption_id: string, source: string, text: string) => ({
    caption_id,
    source,
    text,
  });
  const p = project({
    captions: ["a", "b", "c"].map((id, i) =>
      caption(id, i * 1000, i * 1000 + 900, `linje ${id}`),
    ),
    translations: [
      {
        language: "en",
        lines: [line("a", "linje a", "line a"), line("b", "gammel", "old")],
      },
    ],
  });

  it("knows which lines changed after they were translated", () => {
    expect(translationRows(p, "en").map((r) => r.status)).toEqual([
      "translated",
      "outdated",
      "missing",
    ]);
    expect(translationRows(p, "nn").every((r) => r.status === "missing")).toBe(
      true,
    );
  });

  it("counts a line the user has corrected as up to date", () => {
    const next = writeLine(p, "en", "b", "line b");
    expect(translationRows(next, "en")[1]).toMatchObject({
      text: "line b",
      status: "translated",
    });
  });
});

// The same cases as `services/export.rs`.
describe("lines in a subtitle file", () => {
  it("are split as the engine splits them", () => {
    expect(
      twoLines(
        "Jeg møtte en gang en mann på Grorud som sa til meg at det var seint.",
      ),
    ).toEqual([
      "Jeg møtte en gang en mann på Grorud",
      "som sa til meg at det var seint.",
    ]);
    expect(twoLines("Hei.")).toEqual(["Hei."]);
  });

  it("are too long past two lines of 42", () => {
    expect(tooLong("a".repeat(42))).toBe(false);
    expect(tooLong("a".repeat(43))).toBe(true);
    expect(tooLong(`${"ab ".repeat(27)}ab`)).toBe(false);
    expect(tooLong(`${"ab ".repeat(29)}ab`)).toBe(true);
  });
});
