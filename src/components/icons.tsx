const PATHS = {
  check: "M3 8.5l3.5 3.5L13 4.5",
  question: "M5.4 6a2.6 2.6 0 1 1 3.7 2.3C8.3 8.7 8 9.1 8 10.2M8 12.8v.5",
  bang: "M8 2.6v7M8 12.6v.6",
  clock: "M8 1.8a6.2 6.2 0 1 0 0 12.4a6.2 6.2 0 0 0 0-12.4M8 4.8V8l2.4 1.6",
  work: "M8 1.8a6.2 6.2 0 1 1-6.2 6.2M8 8h.1",
  book: "M3.5 2.5h9v11h-9zM6 2.5v11",
  wave: "M2 6.5v3M5 4v8M8 2.5v11M11 5v6M14 6.5v3",
  video: "M1.8 4h8.4v8H1.8zM10.2 7l4-2.4v6.8L10.2 9z",
  doc: "M4 2h5l3 3v9H4zM6 8h4M6 11h4",
  subs: "M1.8 3.5h12.4v9H1.8zM4.2 9.7h3.4M9.4 9.7h2.4",
  person:
    "M8 2.4a2.7 2.7 0 1 0 0 5.4a2.7 2.7 0 0 0 0-5.4M3 14c.4-3 2.2-4.5 5-4.5s4.6 1.5 5 4.5",
  number: "M6.2 2.5L4.7 13.5M11.4 2.5L9.9 13.5M2.5 6h11.5M2 10h11.5",
  word: "M3 3.8V3h10v.8M8 3v10M6 13h4",
  cross: "M3 3l10 10M13 3L3 13",
  plus: "M8 2.5v11M2.5 8h11",
  pause: "M5 3v10M11 3v10",
} as const;

export type IconName = keyof typeof PATHS;

export function Icon({ name, size = 16 }: { name: IconName; size?: number }) {
  return (
    <svg
      aria-hidden="true"
      width={size}
      height={size}
      viewBox="0 0 16 16"
      className="flex-none"
    >
      <path
        d={PATHS[name]}
        stroke="currentColor"
        strokeWidth={name === "pause" ? 3 : 2}
        strokeLinecap="square"
        fill="none"
      />
    </svg>
  );
}

export function PlayIcon() {
  return (
    <svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16">
      <path d="M4 2l10 6-10 6z" fill="currentColor" />
    </svg>
  );
}
