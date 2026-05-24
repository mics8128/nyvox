import type {
  ButtonHTMLAttributes,
  InputHTMLAttributes,
  ReactNode,
  TextareaHTMLAttributes,
} from "react";
import * as RSelect from "@radix-ui/react-select";
import { useT } from "../i18n";
import type { MessageKey } from "../i18n/en";

/** Tiny className joiner — avoids pulling in a clsx dependency. */
export function cx(...parts: Array<string | false | null | undefined>): string {
  return parts.filter(Boolean).join(" ");
}

// ---------------------------------------------------------------------------
// Layout primitives
// ---------------------------------------------------------------------------

export function Section(props: { title: string; description?: string; children: ReactNode }) {
  return (
    <section className="flex flex-col">
      <header className="mb-5">
        <h1 className="m-0 text-2xl font-semibold tracking-tight text-text">{props.title}</h1>
        {props.description ? (
          <p className="mt-1.5 max-w-[60ch] text-sm leading-relaxed text-text-muted">
            {props.description}
          </p>
        ) : null}
      </header>
      <div className="flex flex-col gap-4">{props.children}</div>
    </section>
  );
}

export function Card(props: { title?: string; children: ReactNode; className?: string }) {
  return (
    <div className={cx("rounded-card border border-border bg-surface-elevated/70 backdrop-blur-xs p-5 shadow-card transition-all duration-200 hover:border-border-strong", props.className)}>
      {props.title ? (
        <h2 className="m-0 mb-3 text-xs font-semibold uppercase tracking-[0.08em] text-text-faint">
          {props.title}
        </h2>
      ) : null}
      <div className="flex flex-col gap-3">{props.children}</div>
    </div>
  );
}

/** A label | control row that stacks on narrow widths; hint sits below. */
export function Field(props: { label: string; children: ReactNode; hint?: string }) {
  return (
    <div className="grid grid-cols-[minmax(120px,150px)_1fr] items-baseline gap-x-3 gap-y-1 max-[520px]:grid-cols-1">
      <div className="text-sm text-text-muted">{props.label}</div>
      <div className="min-w-0 text-[0.95rem] text-text">{props.children}</div>
      {props.hint ? (
        <div className="col-span-full text-xs text-text-faint">{props.hint}</div>
      ) : null}
    </div>
  );
}

/**
 * The standard settings line: label (+optional hint) on the left, the control
 * (and optional status) on the right; stacks on narrow widths. Prefer this for
 * newly migrated rows over the legacy two-column `Field`.
 */
export function SettingRow(props: {
  label: string;
  hint?: string;
  htmlFor?: string;
  control?: ReactNode;
  status?: ReactNode;
}) {
  return (
    <div className="flex items-start justify-between gap-4 max-[520px]:flex-col max-[520px]:items-stretch">
      <div className="min-w-0">
        <label className="text-sm font-medium text-text" htmlFor={props.htmlFor}>
          {props.label}
        </label>
        {props.hint ? <p className="mt-0.5 text-xs text-text-faint">{props.hint}</p> : null}
      </div>
      <div className="flex shrink-0 items-center gap-2 max-[520px]:shrink">
        {props.status}
        {props.control}
      </div>
    </div>
  );
}

export type BannerTone = "info" | "warn" | "error";

const BANNER_TONES: Record<BannerTone, string> = {
  info: "bg-accent-soft border-accent/30",
  warn: "bg-warn-soft border-warn/40",
  error: "bg-bad-soft border-bad/40",
};

export function Banner(props: { tone?: BannerTone; title?: string; children: ReactNode }) {
  const tone = props.tone ?? "info";
  return (
    <div className={cx("rounded-card border p-3 text-sm text-text", BANNER_TONES[tone])} role="note">
      {props.title ? <div className="mb-1 font-semibold">{props.title}</div> : null}
      <div className="text-text-muted">{props.children}</div>
    </div>
  );
}

// ---------------------------------------------------------------------------
// Status badges
// ---------------------------------------------------------------------------

export type ReadyState = "ok" | "warn" | "bad" | "unknown";

const BADGE_KEYS: Record<ReadyState, MessageKey> = {
  ok: "badge.ready",
  warn: "badge.check",
  bad: "badge.blocked",
  unknown: "badge.unknown",
};

const BADGE_STYLES: Record<ReadyState, string> = {
  ok: "bg-ok-soft text-ok border-ok/30",
  warn: "bg-warn-soft text-warn border-warn/30",
  bad: "bg-bad-soft text-bad border-bad/30",
  unknown: "bg-surface-input text-text-faint border-border",
};

export function StatusBadge(props: { state: ReadyState; children?: ReactNode }) {
  const t = useT();
  const label = props.children ?? t(BADGE_KEYS[props.state]);
  return (
    <span
      className={cx(
        "inline-flex items-center rounded-full border px-2.5 py-0.5 text-xs font-semibold shadow-xs",
        BADGE_STYLES[props.state],
      )}
    >
      {label}
    </span>
  );
}

export function boolBadge(value: boolean) {
  return <StatusBadge state={value ? "ok" : "bad"} />;
}

// ---------------------------------------------------------------------------
// Form control primitives (controlled, themed, accessible)
// ---------------------------------------------------------------------------

const FOCUS_RING =
  "focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent/80 focus-visible:ring-2 focus-visible:ring-accent/20";

export type ButtonVariant = "primary" | "ghost" | "danger";

const BUTTON_VARIANTS: Record<ButtonVariant, string> = {
  primary: "bg-accent text-accent-contrast hover:brightness-105 active:scale-[0.98]",
  ghost:
    "bg-surface-input/50 text-text border border-border-strong hover:bg-surface-elevated hover:text-text active:scale-[0.98]",
  danger: "bg-transparent text-bad border border-bad/40 hover:bg-bad-soft active:scale-[0.98]",
};

export function Button({
  variant = "primary",
  className,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: ButtonVariant }) {
  return (
    <button
      className={cx(
        "inline-flex items-center justify-center gap-2 rounded-lg px-4 py-2 text-sm font-semibold transition-all duration-150 disabled:cursor-not-allowed disabled:opacity-50",
        BUTTON_VARIANTS[variant],
        FOCUS_RING,
        className,
      )}
      {...rest}
    />
  );
}

const INPUT_BASE =
  "w-full rounded-lg border border-border-strong bg-surface-input px-3 py-2 text-sm text-text placeholder:text-text-faint disabled:cursor-not-allowed disabled:opacity-50 transition-all duration-150 hover:border-text-faint focus:border-accent";

export function TextInput({
  className,
  ...rest
}: InputHTMLAttributes<HTMLInputElement>) {
  return <input className={cx(INPUT_BASE, FOCUS_RING, className)} {...rest} />;
}

export function Textarea({
  className,
  ...rest
}: TextareaHTMLAttributes<HTMLTextAreaElement>) {
  return <textarea className={cx(INPUT_BASE, "resize-y", FOCUS_RING, className)} {...rest} />;
}

// A styled dropdown built on Radix Select so the trigger shares the exact field
// shell as TextInput (border / height / radius / focus ring) with a custom
// chevron, and the menu uses the same themed surface as the rest of the UI.
export function Select(props: {
  value: string;
  onValueChange: (value: string) => void;
  children: ReactNode;
  id?: string;
  disabled?: boolean;
  placeholder?: string;
  "aria-label"?: string;
}) {
  return (
    <RSelect.Root value={props.value} onValueChange={props.onValueChange} disabled={props.disabled}>
      <RSelect.Trigger
        id={props.id}
        aria-label={props["aria-label"]}
        className={cx(
          INPUT_BASE,
          "flex cursor-pointer items-center justify-between gap-2 text-left",
          FOCUS_RING,
        )}
      >
        <RSelect.Value placeholder={props.placeholder} />
        <RSelect.Icon className="shrink-0 text-text-faint">
          <ChevronDownIcon />
        </RSelect.Icon>
      </RSelect.Trigger>
      <RSelect.Portal>
        <RSelect.Content
          position="popper"
          sideOffset={4}
          className="z-50 max-h-72 min-w-[var(--radix-select-trigger-width)] overflow-hidden rounded-card border border-border bg-surface-elevated shadow-pop"
        >
          <RSelect.Viewport className="p-1">{props.children}</RSelect.Viewport>
        </RSelect.Content>
      </RSelect.Portal>
    </RSelect.Root>
  );
}

export function SelectItem(props: { value: string; children: ReactNode; disabled?: boolean }) {
  return (
    <RSelect.Item
      value={props.value}
      disabled={props.disabled}
      className="relative flex cursor-pointer select-none items-center rounded-md py-1.5 pl-7 pr-3 text-sm text-text outline-none data-[disabled]:cursor-not-allowed data-[disabled]:opacity-50 data-[highlighted]:bg-surface-input data-[state=checked]:font-semibold"
    >
      <RSelect.ItemIndicator className="absolute left-2 inline-flex items-center text-accent">
        <CheckIcon />
      </RSelect.ItemIndicator>
      <RSelect.ItemText>{props.children}</RSelect.ItemText>
    </RSelect.Item>
  );
}

function ChevronDownIcon() {
  return (
    <svg aria-hidden="true" viewBox="0 0 16 16" fill="none" className="h-4 w-4">
      <path d="m4 6 4 4 4-4" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

function CheckIcon() {
  return (
    <svg aria-hidden="true" viewBox="0 0 16 16" fill="none" className="h-3.5 w-3.5">
      <path d="m3.5 8.5 3 3 6-7" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

export function Toggle(props: {
  checked: boolean;
  onChange: (next: boolean) => void;
  label?: ReactNode;
  id?: string;
  disabled?: boolean;
  "aria-label"?: string;
}) {
  const button = (
    <button
      type="button"
      role="switch"
      id={props.id}
      aria-checked={props.checked}
      aria-label={props["aria-label"]}
      disabled={props.disabled}
      onClick={() => props.onChange(!props.checked)}
      className={cx(
        "relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors disabled:cursor-not-allowed disabled:opacity-50",
        props.checked ? "bg-accent" : "border border-border-strong bg-surface-input",
        FOCUS_RING,
      )}
    >
      <span
        className={cx(
          "inline-block h-4 w-4 rounded-full bg-white shadow transition-transform",
          props.checked ? "translate-x-[18px]" : "translate-x-0.5",
        )}
      />
    </button>
  );
  if (props.label === undefined) return button;
  return (
    <label className="inline-flex cursor-pointer items-center gap-2 text-sm text-text">
      {button}
      <span>{props.label}</span>
    </label>
  );
}

export type SegmentOption<T extends string> = { value: T; label: ReactNode };

export function SegmentedControl<T extends string>(props: {
  value: T;
  onChange: (next: T) => void;
  options: SegmentOption<T>[];
  "aria-label"?: string;
  disabled?: boolean;
  id?: string;
}) {
  return (
    <div
      role="group"
      id={props.id}
      aria-label={props["aria-label"]}
      className="inline-flex max-w-full overflow-hidden rounded-lg border border-border-strong"
    >
      {props.options.map((opt, i) => {
        const active = opt.value === props.value;
        return (
          <button
            key={opt.value}
            type="button"
            aria-pressed={active}
            disabled={props.disabled}
            onClick={() => props.onChange(opt.value)}
            className={cx(
              "px-3.5 py-1.5 text-sm transition-colors disabled:cursor-not-allowed disabled:opacity-50",
              i > 0 && "border-l border-border-strong",
              active
                ? "bg-accent text-accent-contrast"
                : "bg-surface-input text-text-muted hover:text-text",
              FOCUS_RING,
            )}
          >
            {opt.label}
          </button>
        );
      })}
    </div>
  );
}

export function SearchField({
  className,
  ...rest
}: InputHTMLAttributes<HTMLInputElement>) {
  return (
    <div className="relative">
      <svg
        aria-hidden="true"
        viewBox="0 0 20 20"
        fill="none"
        className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-text-faint"
      >
        <circle cx="9" cy="9" r="6" stroke="currentColor" strokeWidth="1.6" />
        <path d="m14 14 3 3" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
      </svg>
      <input
        type="search"
        className={cx(INPUT_BASE, "pl-9", FOCUS_RING, className)}
        {...rest}
      />
    </div>
  );
}
