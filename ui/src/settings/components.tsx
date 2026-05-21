import type { ReactNode } from "react";
import { useT } from "../i18n";
import type { MessageKey } from "../i18n/en";

export function Section(props: { title: string; description?: string; children: ReactNode }) {
  return (
    <section className="section">
      <header className="section-head">
        <h1>{props.title}</h1>
        {props.description ? <p className="section-desc">{props.description}</p> : null}
      </header>
      <div className="section-body">{props.children}</div>
    </section>
  );
}

export function Field(props: { label: string; children: ReactNode; hint?: string }) {
  return (
    <div className="field">
      <div className="field-label">{props.label}</div>
      <div className="field-value">{props.children}</div>
      {props.hint ? <div className="field-hint">{props.hint}</div> : null}
    </div>
  );
}

export type ReadyState = "ok" | "warn" | "bad" | "unknown";

const BADGE_KEYS: Record<ReadyState, MessageKey> = {
  ok: "badge.ready",
  warn: "badge.check",
  bad: "badge.blocked",
  unknown: "badge.unknown",
};

export function StatusBadge(props: { state: ReadyState; children?: ReactNode }) {
  const t = useT();
  const label = props.children ?? t(BADGE_KEYS[props.state]);
  return <span className={`badge badge-${props.state}`}>{label}</span>;
}

export function boolBadge(value: boolean) {
  return <StatusBadge state={value ? "ok" : "bad"} />;
}

export function Card(props: { title: string; children: ReactNode }) {
  return (
    <div className="card">
      <h2 className="card-title">{props.title}</h2>
      <div className="card-body">{props.children}</div>
    </div>
  );
}
