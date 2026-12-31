import { expect, it } from "vitest";
import type { Style } from "./bindings/Style";
import { sizeOf, withLook } from "./looks";

const look = (id: string, font_size_px: number) =>
  ({
    id,
    font_size_px,
    align_h: "center",
    align_v: "bottom",
    anchor: "bc",
  }) as Style;

it("keeps the size and place the user chose when the look changes", () => {
  const box = look("look:box", 52);
  const large = look("look:large", 76);
  const mine = { ...box, font_size_px: 68, align_v: "top", anchor: "tc" };
  expect(sizeOf(mine, box)).toBe("large");
  const next = withLook(mine, box, large);
  expect(next).toMatchObject({
    id: "look:large",
    align_v: "top",
    anchor: "tc",
  });
  expect(sizeOf(next, large)).toBe("large");
});
