import type { ReactNode } from "react";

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

export function StatusBadge(props: { state: ReadyState; children?: ReactNode }) {
  const label =
    props.children ??
    { ok: "ready", warn: "check", bad: "blocked", unknown: "unknown" }[props.state];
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
