import { describe, expect, it } from "vitest";
import {
  clock,
  errorText,
  exactClock,
  fileName,
  folderOf,
  length,
  shortFolder,
  size,
  spelled,
} from "./format";
import { translate } from "./i18n";

describe("format", () => {
  it("says that a download was damaged, not that the net is gone", () => {
    const say = errorText({ code: "checksum", message: "x" }, (key) =>
      translate("no", key),
    );
    expect(say).toBe("Filen ble skadet under nedlasting. Prøv igjen.");
  });

  it("writes times", () => {
    expect(clock(0)).toBe("00:00");
    expect(clock(872_000)).toBe("14:32");
    expect(clock(3_872_000)).toBe("1:04:32");
    expect(clock(-5)).toBe("00:00");
    expect(exactClock(872_540)).toBe("14:32.5");
  });

  it("writes lengths", () => {
    expect(length(4_320_000, "no")).toBe("1 t 12 min");
    expect(length(4_320_000, "en")).toBe("1 h 12 min");
    expect(length(12_400, "no")).toBe("12 s");
  });

  it("writes sizes the way each language does", () => {
    expect(size(1_080_000_000, "no")).toBe("1,1 GB");
    expect(size(1_080_000_000, "en")).toBe("1.1 GB");
    expect(size(34_000_000, "no")).toBe("34 MB");
    expect(size(450e9, "no")).toBe("450 GB");
  });

  it("spells small numbers", () => {
    expect(spelled(2, "no")).toBe("To");
    expect(spelled(12, "en")).toBe("Twelve");
    expect(spelled(13, "no")).toBe("13");
  });

  it("takes paths from both kinds of machine apart", () => {
    expect(fileName("/a/b/preken.mp4")).toBe("preken.mp4");
    expect(fileName("C:\\a\\b\\preken.mp4")).toBe("preken.mp4");
    expect(folderOf("C:\\a\\b\\preken.mp4")).toBe("C:\\a\\b");
    expect(shortFolder("/Users/x/Filmer/Preken")).toBe("Filmer / Preken");
  });
});
