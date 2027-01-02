/** The one video or sound playing. Views share it, so the time survives a change of step. */
import { create } from "zustand";

interface Player {
  ms: number;
  playing: boolean;
  /** The page cannot play the video itself, so it plays the sound and shows still pictures. */
  soundOnly: boolean;
}

export const usePlayer = create<Player>(() => ({
  ms: 0,
  playing: false,
  soundOnly: false,
}));

let el: HTMLMediaElement | null = null;
let stopAt = Infinity;
let frame = 0;

function follow() {
  cancelAnimationFrame(frame);
  if (!el) return;
  const ms = el.currentTime * 1000;
  if (ms >= stopAt) {
    el.pause();
    stopAt = Infinity;
  }
  usePlayer.setState({ ms });
  if (!el.paused) frame = requestAnimationFrame(follow);
}

const onPlay = () => {
  usePlayer.setState({ playing: true });
  follow();
};
const onPause = () => {
  usePlayer.setState({ playing: false });
  follow();
};

/** Use `next` from now on, at the time we were at. Returns how to let go of it. */
export function attach(next: HTMLMediaElement): () => void {
  el = next;
  const start = () => {
    next.currentTime = usePlayer.getState().ms / 1000;
  };
  if (next.readyState > 0) start();
  next.addEventListener("loadedmetadata", start);
  next.addEventListener("play", onPlay);
  next.addEventListener("pause", onPause);
  next.addEventListener("seeked", follow);
  return () => {
    next.pause();
    next.removeEventListener("loadedmetadata", start);
    next.removeEventListener("play", onPlay);
    next.removeEventListener("pause", onPause);
    next.removeEventListener("seeked", follow);
    cancelAnimationFrame(frame);
    if (el === next) el = null;
    usePlayer.setState({ playing: false });
  };
}

function start() {
  // Refused if the user has not touched the page yet. They can press play.
  el?.play().catch(() => {});
}

export function seek(ms: number) {
  usePlayer.setState({ ms: Math.max(0, ms) });
  if (el) el.currentTime = Math.max(0, ms) / 1000;
}

export function toggle() {
  stopAt = Infinity;
  if (el?.paused) start();
  else el?.pause();
}

export function stop() {
  stopAt = Infinity;
  el?.pause();
}

/** Play from `from` to `to`, with a breath of sound on each side. */
export function playPart(from: number, to: number) {
  stopAt = to + 250;
  seek(from - 250);
  start();
}

/** For a new recording. */
export function rewind() {
  stop();
  usePlayer.setState({ ms: 0, playing: false, soundOnly: false });
}
