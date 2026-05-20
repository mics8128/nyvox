import type { Loadable, UiDiagnostics } from "../../lib/types";
import { Card, Field, Section, StatusBadge, boolBadge } from "../components";

export function DiagnosticsSection(props: {
  diagnostics: Loadable<UiDiagnostics>;
  onReload: () => void;
}) {
  const { diagnostics, onReload } = props;

  return (
    <Section title="Diagnostics" description="權限、辨識供應商與最近一次 session 的狀態。">
      <div className="section-toolbar">
        <button onClick={onReload}>重新整理</button>
      </div>

      {diagnostics.status === "loading" && <p className="muted">讀取診斷中…</p>}
      {diagnostics.status === "error" && (
        <Card title="Error">
          <pre className="error-pre">{diagnostics.message}</pre>
        </Card>
      )}
      {diagnostics.status === "ready" && (
        <DiagnosticsBody value={diagnostics.value} />
      )}
    </Section>
  );
}

function DiagnosticsBody(props: { value: UiDiagnostics }) {
  const d = props.value;
  const noSession = d.last_session_status === "none";

  return (
    <>
      <Card title="Permissions">
        <Field label="Microphone">{boolBadge(d.microphone_ready)}</Field>
        <Field label={d.accessibility_label}>{boolBadge(d.accessibility_ready)}</Field>
        <Field label={d.input_monitoring_label}>{boolBadge(d.input_monitoring_ready)}</Field>
      </Card>

      <Card title="Provider">
        <Field label="Endpoint host">
          <code>{d.endpoint_host}</code>
        </Field>
        <Field label="Credential present">{boolBadge(d.credential_present)}</Field>
        <Field label="Credential source">
          <code>{d.credential_source}</code>
        </Field>
        <Field label="Capability">
          <code>{d.provider_capability}</code>
        </Field>
        <Field label="Upload encoder">
          <code>{d.selected_upload_encoder}</code>
        </Field>
        <Field label="Network reachable">{boolBadge(d.network_reachable)}</Field>
      </Card>

      <Card title="Last session">
        {noSession ? (
          <Field label="Status">
            <StatusBadge state="unknown">no session yet</StatusBadge>
          </Field>
        ) : (
          <Field label="Status">
            <code>{d.last_session_status}</code>
          </Field>
        )}
        <Field label="Privacy-safe diagnostics">{boolBadge(d.privacy_safe)}</Field>
      </Card>
    </>
  );
}
