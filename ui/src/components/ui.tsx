import type {
  ButtonHTMLAttributes,
  InputHTMLAttributes,
  ReactNode,
  SelectHTMLAttributes,
} from "react";

type Variant = "primary" | "default" | "danger" | "ghost";
const variants: Record<Variant, string> = {
  primary: "bg-act text-white border-act hover:bg-act-dark",
  default: "bg-white text-ink border-line hover:bg-paper",
  danger: "bg-white text-bad border-bad/40 hover:bg-bad/5",
  ghost: "bg-transparent text-act border-transparent hover:bg-act/5",
};

export function Button({
  variant = "default",
  busy,
  className = "",
  children,
  ...p
}: ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: Variant;
  busy?: boolean;
}) {
  return (
    <button
      {...p}
      disabled={p.disabled || busy}
      className={`inline-flex h-8 items-center gap-2 rounded-md border px-3 font-medium transition-colors disabled:cursor-not-allowed disabled:opacity-50 ${variants[variant]} ${className}`}
    >
      {busy && <Spinner small />}
      {children}
    </button>
  );
}

export function Spinner({ small }: { small?: boolean }) {
  return (
    <span
      role="status"
      aria-label="Đang xử lý"
      className={`inline-block animate-spin rounded-full border-2 border-current border-r-transparent ${small ? "h-3.5 w-3.5" : "h-5 w-5"}`}
    />
  );
}

export function Loading({ text = "Đang tải…" }: { text?: string }) {
  return (
    <div className="flex items-center gap-3 p-8 text-muted">
      <Spinner /> {text}
    </div>
  );
}

export function Field({
  label,
  hint,
  children,
}: {
  label: string;
  hint?: string;
  children: ReactNode;
}) {
  return (
    <label className="flex flex-col gap-1">
      <span className="text-[12px] font-medium text-ink-soft">{label}</span>
      {children}
      {hint && <span className="text-[11px] text-muted">{hint}</span>}
    </label>
  );
}

const control =
  "h-8 rounded-md border border-line bg-white px-2.5 text-[13px] text-ink focus:border-act focus:ring-2 focus:ring-act/15 focus:outline-none disabled:bg-paper";
export const Input = ({
  className = "",
  ...p
}: InputHTMLAttributes<HTMLInputElement>) => (
  <input {...p} className={`${control} ${className}`} />
);
export const Select = ({
  className = "",
  ...p
}: SelectHTMLAttributes<HTMLSelectElement>) => (
  <select {...p} className={`${control} ${className}`} />
);

/** A titled section of a page. Sections are plain panels with a header strip, not floating cards. */
export function Panel({
  title,
  actions,
  children,
  className = "",
}: {
  title?: ReactNode;
  actions?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  return (
    <section
      className={`overflow-hidden rounded-xl border border-line bg-white ${className}`}
    >
      {(title || actions) && (
        <header className="flex min-h-11 items-center justify-between gap-3 border-b border-line px-4 py-2">
          <h2 className="text-[14px] font-semibold">{title}</h2>
          <div className="flex items-center gap-2">{actions}</div>
        </header>
      )}
      <div>{children}</div>
    </section>
  );
}

export function PageHeader({
  title,
  description,
  actions,
}: {
  title: string;
  description?: string;
  actions?: ReactNode;
}) {
  return (
    <div className="mb-4 flex items-end justify-between gap-4">
      <div>
        <h1 className="text-[24px] font-bold leading-tight tracking-[-0.01em]">
          {title}
        </h1>
        {description && (
          <p className="mt-1 max-w-[70ch] text-muted">{description}</p>
        )}
      </div>
      <div className="flex items-center gap-2">{actions}</div>
    </div>
  );
}

const tones = {
  ok: "bg-ok/10 text-ok",
  warn: "bg-warn/10 text-warn",
  bad: "bg-bad/10 text-bad",
  info: "bg-act/10 text-act",
  muted: "bg-paper text-muted",
  gold: "bg-gold-bg text-[#7a5a12]",
};
export function Badge({
  tone = "muted",
  children,
}: {
  tone?: keyof typeof tones;
  children: ReactNode;
}) {
  return (
    <span
      className={`inline-flex items-center rounded-full px-2 py-0.5 text-[11px] font-semibold ${tones[tone]}`}
    >
      {children}
    </span>
  );
}

export const STATUS: Record<
  string,
  { label: string; tone: keyof typeof tones }
> = {
  PREVIEW: { label: "Bản xem trước", tone: "info" },
  APPROVED: { label: "Đã duyệt", tone: "ok" },
  SUPERSEDED: { label: "Đã thay thế", tone: "muted" },
  OK: { label: "Hợp lệ", tone: "ok" },
  WARNING: { label: "Có cảnh báo", tone: "warn" },
  FAILED: { label: "Bị từ chối", tone: "bad" },
};

export function Warnings({
  items,
  empty = "Không có cảnh báo.",
}: {
  items: string[];
  empty?: string;
}) {
  if (!items.length) return <p className="px-4 py-3 text-ok">{empty}</p>;
  return (
    <ul className="divide-y divide-line">
      {items.map((w, i) => (
        <li key={i} className="flex gap-2 px-4 py-2 text-warn">
          <span aria-hidden>⚠</span>
          <span>{w}</span>
        </li>
      ))}
    </ul>
  );
}

export function Empty({
  title,
  children,
}: {
  title: string;
  children?: ReactNode;
}) {
  return (
    <div className="flex flex-col items-start gap-2 p-8">
      <p className="font-semibold">{title}</p>
      {children && <div className="text-muted">{children}</div>}
    </div>
  );
}

/** Label/value pair for the facts strip on top of pages. */
export function Fact({
  label,
  value,
  sub,
}: {
  label: string;
  value: ReactNode;
  sub?: ReactNode;
}) {
  return (
    <div className="min-w-0 px-4 py-3">
      <div className="text-[12px] text-muted">{label}</div>
      <div className="mt-0.5 text-[20px] font-semibold tabular-nums">
        {value}
      </div>
      {sub && <div className="mt-0.5 text-[12px] text-muted">{sub}</div>}
    </div>
  );
}
