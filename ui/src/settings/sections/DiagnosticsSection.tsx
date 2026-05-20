import { useState } from "react";
import { testRealtimeStreaming } from "../../lib/api";
import type { Loadable, UiDiagnostics } from "../../lib/types";
import { Card, Field, Section, StatusBadge, boolBadge } from "../components";

export function DiagnosticsSection(props: {
  diagnostics: Loadable<UiDiagnostics>;
  onReload: () => void;
}) {
  const { diagnostics, onReload } = props;

  return (
    <Section title="Diagnostics" description="檢查權限、供應商與最近一次語音輸入。">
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
  const [smoke, setSmoke] = useState<{
    status: "idle" | "running" | "done" | "error";
    message?: string;
    details?: string;
  }>({ status: "idle" });

  async function runRealtimeSmoke() {
    setSmoke({ status: "running" });
    try {
      const result = await testRealtimeStreaming();
      setSmoke({
        status: "done",
        message: result.message,
        details: `${result.status} · events ${result.event_counts.ready}/${result.event_counts.committed}/${result.event_counts.delta}/${result.event_counts.completed} · final ${result.final_ms ?? "-"}ms · misses ${result.budget_misses.length ? result.budget_misses.join(",") : "none"}`,
      });
    } catch (error) {
      setSmoke({
        status: "error",
        message: error instanceof Error ? error.message : String(error),
      });
    }
  }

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
        <Field label="Optimized streaming">
          <code>{d.optimized_streaming_status}</code>
        </Field>
        <Field label="Realtime endpoint">
          <code>{d.realtime_endpoint_host}</code>
        </Field>
        <Field label="Realtime model">
          <code>{d.realtime_model}</code>
        </Field>
        <Field label="Upload encoder">
          <code>{d.selected_upload_encoder}</code>
        </Field>
        <Field label="Network reachable">{boolBadge(d.network_reachable)}</Field>
        <div className="section-toolbar">
          <button onClick={runRealtimeSmoke} disabled={smoke.status === "running"}>
            {smoke.status === "running" ? "測試中…" : "測試 realtime 串流"}
          </button>
        </div>
        {smoke.message && (
          <Field label="Realtime smoke">
            <span>
              {smoke.message}
              {smoke.details ? ` (${smoke.details})` : ""}
            </span>
          </Field>
        )}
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
        <Field label="Privacy-safe">{boolBadge(d.privacy_safe)}</Field>
      </Card>

      {d.platform === "windows" && (
        <Card title="Windows AutoInsert">
          <Field label="Available">{boolBadge(d.windows_native_insertion_available)}</Field>
          <Field label="Backend">
            <code>{d.windows_native_insertion_backend}</code>
          </Field>
          <Field label="Clipboard-free">
            {boolBadge(d.windows_native_insertion_clipboard_free_auto_insert)}
          </Field>
          <Field label="Remediation">
            <code>{d.windows_native_insertion_remediation}</code>
          </Field>
        </Card>
      )}

      <Card title="Hotkey">
        <Field label="Registered">{boolBadge(d.hotkey_registered)}</Field>
        <Field label="Backend">
          <code>{d.hotkey_backend}</code>
        </Field>
        <Field label="Configured">
          <code>{d.hotkey_configured_binding}</code>
        </Field>
        <Field label="Binding">
          <code>{d.hotkey_binding}</code>
        </Field>
        <Field label="Fallback active">{boolBadge(d.hotkey_fallback_active)}</Field>
        <Field label="Remediation">
          <code>{d.hotkey_remediation}</code>
        </Field>
      </Card>
    </>
  );
}
