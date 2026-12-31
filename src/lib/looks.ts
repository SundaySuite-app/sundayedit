/** Size and place belong to the user; the rest comes from the look they chose. */
import type { Style } from "./bindings/Style";

export const SIZES = { small: 0.75, medium: 1, large: 1.3 } as const;
export type Size = keyof typeof SIZES;

export const sizeOf = (s: Style, look: Style): Size => {
  const ratio = s.font_size_px / look.font_size_px;
  return (Object.keys(SIZES) as Size[]).reduce((a, b) =>
    Math.abs(SIZES[b] - ratio) < Math.abs(SIZES[a] - ratio) ? b : a,
  );
};

/** `look` with the size and place chosen for `now`. */
export function withLook(now: Style, from: Style, look: Style): Style {
  return {
    ...look,
    font_size_px: Math.round(look.font_size_px * SIZES[sizeOf(now, from)]),
    align_h: now.align_h,
    align_v: now.align_v,
    anchor: now.anchor,
  };
}
