/** The pieces every view is made of. */
import {
  useEffect,
  useId,
  useRef,
  type ButtonHTMLAttributes,
  type ReactNode,
} from "react";
import { useT } from "@/lib/i18n";
import { INK, type Tone } from "./tone";
import { Icon, type IconName } from "./icons";

const TINT: Record<Tone, string> = {
  doubt: "bg-doubt/17",
  done: "bg-done/17",
  work: "bg-work/17",
  error: "bg-error/17",
  muted: "bg-muted/17",
};
const FILL: Record<Tone, string> = {
  doubt: "bg-doubt",
  done: "bg-done",
  work: "bg-work",
  error: "bg-error",
  muted: "bg-muted",
};

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  kind?: "primary" | "plain" | "danger" | "quiet";
}

const KIND = {
  primary: "bg-ink text-ground border-ink hover:bg-white",
  plain: "border-edge text-ink hover:bg-raised",
  danger: "border-edge text-error hover:bg-error/17",
  quiet: "border-transparent text-ink underline hover:bg-raised",
};

export function Button({ kind = "plain", className, ...rest }: ButtonProps) {
  return (
    <button
      type="button"
      className={`rounded-box inline-flex min-h-11 items-center justify-center gap-2 border px-4.5 text-base leading-tight font-semibold whitespace-nowrap disabled:opacity-45 disabled:hover:bg-transparent ${KIND[kind]} ${kind === "primary" ? "disabled:!bg-ink" : ""} ${className ?? ""}`}
      {...rest}
    />
  );
}

/** A label with a symbol: state is never told by colour alone. */
export function Tag({
  icon,
  tone,
  solid,
  children,
}: {
  icon: IconName;
  tone: Tone;
  solid?: boolean;
  children: ReactNode;
}) {
  return (
    <span
      className={`rounded-tag inline-flex min-h-7 items-center gap-1.5 py-0.5 pr-2.5 pl-2 text-[15px] leading-tight font-semibold ${solid ? `${FILL[tone]} text-ground` : `${TINT[tone]} ${INK[tone]}`}`}
    >
      <Icon name={icon} />
      <span>{children}</span>
    </span>
  );
}

export function Count({ n, tone = "doubt" }: { n: number; tone?: Tone }) {
  return (
    <span
      className={`rounded-tag text-ground inline-flex h-[22px] min-w-[22px] items-center justify-center px-1.5 text-sm font-bold ${FILL[tone]}`}
    >
      {n}
    </span>
  );
}

export function Dot({
  icon,
  tone,
  size = 24,
}: {
  icon: IconName;
  tone: Tone;
  size?: number;
}) {
  return (
    <span
      className={`rounded-tag text-ground inline-flex flex-none items-center justify-center ${FILL[tone]}`}
      style={{ width: size, height: size }}
    >
      <Icon name={icon} size={Math.round(size * 0.66)} />
    </span>
  );
}

/** A speaker's colour and letter. */
export function Mark({
  color,
  children,
  size = 26,
}: {
  color: string;
  children: ReactNode;
  size?: number;
}) {
  return (
    <span
      aria-hidden="true"
      className="rounded-tag text-ground inline-flex flex-none items-center justify-center font-bold"
      style={{
        width: size,
        height: size,
        background: color,
        fontSize: size * 0.58,
      }}
    >
      {children}
    </span>
  );
}

export function LangTag({ language }: { language: string }) {
  return (
    <span className="border-edge rounded-tag text-ink inline-block border px-1.5 text-sm font-semibold uppercase">
      {language}
    </span>
  );
}

export const fieldClass =
  "rounded-box border-edge bg-ground text-ink min-h-11 w-full border px-3.5 py-2 text-[17px] leading-snug";

export function Field({
  label,
  help,
  children,
  quiet,
}: {
  label: string;
  help?: string;
  quiet?: boolean;
  children: (id: string) => ReactNode;
}) {
  const id = useId();
  return (
    <div>
      <label
        htmlFor={id}
        className={`mb-1.5 block ${quiet ? "text-muted" : "font-semibold"}`}
      >
        {label}
      </label>
      {children(id)}
      {help && <p className="text-muted mt-2">{help}</p>}
    </div>
  );
}

export function Check({
  checked,
  onChange,
  children,
  disabled,
}: {
  checked: boolean;
  onChange: (on: boolean) => void;
  children: ReactNode;
  disabled?: boolean;
}) {
  return (
    <label className="flex min-h-11 items-center gap-3">
      <input
        type="checkbox"
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
      />
      {children}
    </label>
  );
}

/** Buttons where one is chosen. */
export function Choice<V extends string | number>({
  label,
  options,
  value,
  onChange,
  className = "flex flex-wrap gap-2",
}: {
  label: string;
  options: { value: V; label: string }[];
  value: V | null;
  onChange: (v: V) => void;
  className?: string;
}) {
  const id = useId();
  return (
    <div role="group" aria-labelledby={id}>
      <div id={id} className="mb-2 font-semibold">
        {label}
      </div>
      <div className={className}>
        {options.map((o) => (
          <button
            key={o.value}
            type="button"
            aria-pressed={o.value === value}
            onClick={() => onChange(o.value)}
            className={`rounded-box min-h-11 border px-4 font-semibold ${o.value === value ? "border-ink bg-ink text-ground" : "border-line hover:bg-raised"}`}
          >
            {o.label}
          </button>
        ))}
      </div>
    </div>
  );
}

/** A filter with how many it would show. */
export function Filter({
  on,
  onClick,
  children,
  n,
  icon,
  tone = "muted",
}: {
  on: boolean;
  onClick: () => void;
  children: ReactNode;
  n?: number;
  icon?: IconName;
  tone?: Tone;
}) {
  return (
    <button
      type="button"
      aria-pressed={on}
      onClick={onClick}
      className={`rounded-box inline-flex min-h-11 items-center gap-2.5 border px-3.5 font-semibold ${on ? "border-ink bg-raised" : "border-line hover:bg-raised"}`}
    >
      {icon && (
        <span className={INK[tone]}>
          <Icon name={icon} />
        </span>
      )}
      <span>{children}</span>
      {n !== undefined && (
        <span className={`text-lg font-bold ${INK[tone]}`}>{n}</span>
      )}
    </button>
  );
}

export function Bar({ value, label }: { value: number; label: string }) {
  const pct = Math.round(value * 100);
  return (
    <div
      role="progressbar"
      aria-label={label}
      aria-valuenow={pct}
      aria-valuemin={0}
      aria-valuemax={100}
      className="bg-raised h-3"
    >
      <div className="bg-work h-3" style={{ width: `${pct}%` }} />
    </div>
  );
}

/** Asks before something that cannot be undone, or needs a word more. */
export function Dialog({
  title,
  children,
  action,
  danger,
  onYes,
  onNo,
}: {
  title: string;
  children?: ReactNode;
  action: string;
  danger?: boolean;
  onYes: () => void;
  onNo: () => void;
}) {
  const t = useT();
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  return (
    <dialog
      ref={ref}
      aria-labelledby={id}
      onCancel={(e) => {
        e.preventDefault();
        onNo();
      }}
      className="rounded-box border-line bg-panel text-ink m-auto w-[min(520px,90vw)] border p-7 backdrop:bg-black/65"
    >
      <form
        method="dialog"
        onSubmit={(e) => {
          e.preventDefault();
          onYes();
        }}
      >
        <h2 id={id} className="text-[22px] leading-tight font-semibold">
          {title}
        </h2>
        <div className="text-muted mt-3 text-[17px]">{children}</div>
        <div className="mt-6 flex justify-end gap-3">
          <Button onClick={onNo} autoFocus={danger}>
            {t("cancel")}
          </Button>
          <Button type="submit" kind={danger ? "danger" : "primary"}>
            {action}
          </Button>
        </div>
      </form>
    </dialog>
  );
}

/** Something missing or wrong, what it means, and what to do about it. */
export function Panel({
  icon,
  tone,
  title,
  text,
  children,
}: {
  icon: IconName;
  tone: Tone;
  title: string;
  text?: ReactNode;
  children?: ReactNode;
}) {
  const edge = {
    doubt: "border-t-doubt",
    done: "border-t-done",
    work: "border-t-work",
    error: "border-t-error",
    muted: "border-t-muted",
  }[tone];
  return (
    <section
      className={`rounded-box border-line bg-panel flex min-h-72 flex-col justify-center gap-3.5 border border-t-[5px] p-8 ${edge}`}
    >
      <Dot icon={icon} tone={tone} size={40} />
      <h2 className="text-[25px] leading-tight font-semibold">{title}</h2>
      {text && <div className="text-muted max-w-xl text-lg">{text}</div>}
      <div className="mt-2.5 flex flex-wrap gap-3">{children}</div>
    </section>
  );
}
