import { afterEach, describe, expect, it } from "vitest";
import { allKeys, setLang, t, translate } from "./i18n";

const holes = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]);

describe("texts", () => {
  afterEach(() => setLang("no"));

  it("have the same places to fill in, in both languages", () => {
    for (const key of allKeys)
      for (const n of [1, 2]) {
        // `n` picks singular or plural, and singular often writes the number as a word.
        const [no, en] = (["no", "en"] as const).map((l) =>
          holes(translate(l, key, {}).replace("{n}", n === 1 ? "" : "{n}"))
            .filter((h) => h !== "n")
            .sort(),
        );
        expect(no, key).toEqual(en);
      }
  });

  it("choose between one and many", () => {
    expect(t("nQuestions", { n: 1 })).toBe("1 spørsmål");
    expect(t("scopePlaces", { n: 1 })).toBe("Brukt én gang.");
    expect(t("scopePlaces", { n: 7 })).toContain("7 ganger");
  });

  it("follow the chosen language", () => {
    setLang("en");
    expect(t("recordings")).toBe("Recordings");
    expect(document.documentElement.lang).toBe("en");
  });

  it("leave a name with a dollar sign as it is", () => {
    expect(t("removeX", { x: "$& {n}" })).toBe("Fjern $& {n}");
  });
});
