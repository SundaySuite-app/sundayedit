/** The sound as a strip: one bar for each few pixels, yellow where the AI is in doubt. */
import { useEffect, useRef } from "react";

const BAR = 3;
const GAP = 1;
/** Loudness values a second, as the engine makes them. */
const RATE = 20;

const css = (name: string) =>
  getComputedStyle(document.documentElement).getPropertyValue(name).trim();

export interface WaveProps {
  loudness: Uint8Array | undefined;
  /** The part to show, in ms. */
  from: number;
  to: number;
  height: number;
  /** Where there is doubt. A pair is a stretch, a number a single moment. */
  marks?: (number | [number, number])[];
  /** How much is done, 0..1. The rest is dimmed. */
  done?: number;
  color?: string;
}

export function Wave({
  loudness,
  from,
  to,
  height,
  marks = [],
  done = 1,
  color = "--color-wave",
}: WaveProps) {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    const draw = () => {
      const width = canvas.clientWidth;
      const g = canvas.getContext("2d");
      if (!g || !width) return;
      const scale = window.devicePixelRatio || 1;
      canvas.width = width * scale;
      canvas.height = height * scale;
      g.scale(scale, scale);
      const x = (ms: number) => ((ms - from) / (to - from)) * width;
      const spans = marks.map((m) =>
        typeof m === "number"
          ? [x(m) - 2, x(m) + 2]
          : [x(m[0]), Math.max(x(m[1]), x(m[0]) + 4)],
      );
      g.fillStyle = css("--color-doubt");
      for (const [a, b] of spans) g.fillRect(a, 0, b - a, height);

      const ink = color.startsWith("--") ? css(color) : color;
      const rest = css("--color-line");
      const ground = css("--color-ground");
      const perPixel = (((to - from) / 1000) * RATE) / width;
      const first = (from / 1000) * RATE;
      for (let px = 0; px < width; px += BAR + GAP) {
        let top = 0;
        let sum = 0;
        let n = 0;
        const a = Math.floor(first + px * perPixel);
        const b = Math.max(a + 1, first + (px + BAR + GAP) * perPixel);
        if (loudness)
          for (let i = Math.max(0, a); i < b && i < loudness.length; i++) {
            top = Math.max(top, loudness[i]);
            sum += loudness[i];
            n++;
          }
        // The peak alone makes a long recording one solid block: there is always a loud moment.
        const level = n ? Math.min(top, (sum / n) * 1.6) : 0;
        const h = Math.max(2, (level / 255) * (height - 4));
        const mid = px + BAR / 2;
        const marked = spans.some(([l, r]) => r - l > 6 && mid > l && mid < r);
        g.fillStyle = marked ? ground : px / width < done ? ink : rest;
        g.fillRect(px, (height - h) / 2, BAR, h);
      }
    };
    draw();
    const seen = new ResizeObserver(draw);
    seen.observe(canvas);
    return () => seen.disconnect();
  }, [loudness, from, to, height, marks, done, color]);

  return (
    <canvas
      ref={ref}
      aria-hidden="true"
      className="block w-full"
      style={{ height }}
    />
  );
}
