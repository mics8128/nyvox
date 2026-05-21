import { useState } from "react";
import { testRealtimeStreaming } from "../../lib/api";
import type { Loadable, UiActiveContextDiagnostics, UiDiagnostics } from "../../lib/types";
import { Button, Card, Field, Section, boolBadge } from "../components";
import { useT } from "../../i18n";
import { errorMessageFrom, resultMessage } from "../../lib/errors";

export function DiagnosticsSection(props: {
  diagnostics: Loadable<UiDiagnostics>;
  onReload: () => void;
}) {
  const { diagnostics, onReload } = props;
  const t = useT();

  return (
    <Section title={t("diagnostics.section.title")} description={t("diagnostics.section.desc")}>
      <div className="flex flex-wrap gap-2">
        <Button variant="ghost" onClick={onReload}>
          {t("diagnostics.refresh")}
        </Button>
      </div>

      {diagnostics.status === "loading" && (
        <p className="text-sm text-text-muted">{t("diagnostics.loading")}</p>
      )}
      {diagnostics.status === "error" && (
        <Card title={t("diagnostics.error.title")}>
          <pre className="error-pre">{diagnostics.message}</pre>
        </Card>
      )}
      {diagnostics.status === "ready" && (
        <DiagnosticsBody value={diagnostics.value} />
      )}
    </Section>
  );
}

// Bounded active-context + title-prompt delivery for a session (developer-mode
// only). Shows what foreground context was captured and exactly how the title
// context prompt was delivered (sent text or omission reason).
function ActiveContextView(props: { ctx: UiActiveContextDiagnostics }) {
  const c = props.ctx;
  const app = c.app_name || c.app_identity || "—";
  const role = [c.focused_role, c.focused_subrole].filter(Boolean).join(" / ");
  const shape = c.realtime_shape ? `/${c.realtime_shape}` : "";
  return (
    <div className="diagnostics-event-text">
      <div className="muted">
        ctx app {app}
        {c.pid != null ? ` · pid ${c.pid}` : ""}
        {` · capture ${c.capture_status}`}
        {c.fallback_reason ? ` · fallback ${c.fallback_reason}` : ""}
        {c.target_is_nyvox ? " · target nyvox" : ""}
        {role ? ` · role ${role}` : ""}
      </div>
      {c.window_title ? (
        <div>
          title <code>{c.window_title}</code>
        </div>
      ) : null}
      <div className="muted">
        prompt {c.recognition_path}
        {shape} · {c.model} · supported {c.context_prompt_supported ? "yes" : "no"} · sent{" "}
        {c.context_prompt_sent ? "yes" : "no"}
        {c.context_omission_reason ? ` · omitted ${c.context_omission_reason}` : ""}
      </div>
      {c.context_prompt_text ? (
        <div>
          sent <code>{c.context_prompt_text}</code>
        </div>
      ) : null}
    </div>
  );
}

function DiagnosticsBody(props: { value: UiDiagnostics }) {
  const d = props.value;
  const t = useT();
  const [smoke, setSmoke] = useState<{
    status: "idle" | "running" | "done" | "error";
    message?: string;
    details?: string;
  }>({ status: "idle" });
  const [copyState, setCopyState] = useState<"idle" | "copied" | "error">("idle");

  async function runRealtimeSmoke() {
    setSmoke({ status: "running" });
    try {
      const result = await testRealtimeStreaming();
      setSmoke({
        status: "done",
        message: resultMessage(result.message, t),
        details: `${result.status} · events ${result.event_counts.ready}/${result.event_counts.committed}/${result.event_counts.delta}/${result.event_counts.completed} · final ${result.final_ms ?? "-"}ms · misses ${result.budget_misses.length ? result.budget_misses.join(",") : "none"}`,
      });
    } catch (error) {
      setSmoke({
        status: "error",
        message: errorMessageFrom(error, t),
      });
    }
  }

  async function copyLocalSessionEvents() {
    try {
      await navigator.clipboard.writeText(JSON.stringify(d.local_session_events, null, 2));
      setCopyState("copied");
    } catch {
      setCopyState("error");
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
        <Field label="Capability" hint={d.profile_stale ? t("diagnostics.capability.staleHint") : undefined}>
          <code>{d.provider_capability}</code>
        </Field>
        <Field label="Realtime shape">
          <code>{d.profile.realtime_shape}</code>
        </Field>
        <Field label="Path preference">
          <code>{d.path_preference}</code>
        </Field>
        <Field label="Optimized streaming">
          <code>{d.optimized_streaming_status}</code>
        </Field>
        <Field label="Realtime endpoint">
          <code>{d.realtime_endpoint_host}</code>
        </Field>
        <Field label="Model">
          <code>{d.model}</code>
        </Field>
        <Field label="Fallback model">
          <code>{d.fallback_model}</code>
        </Field>
        <Field label="Upload encoder">
          <code>{d.selected_upload_encoder}</code>
        </Field>
        <Field label="Privacy-safe">{boolBadge(d.privacy_safe)}</Field>
        <div className="flex flex-wrap gap-2">
          <Button variant="ghost" onClick={runRealtimeSmoke} disabled={smoke.status === "running"}>
            {smoke.status === "running"
              ? t("diagnostics.realtime.testing")
              : t("diagnostics.realtime.test")}
          </Button>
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

      <Card title="Local Session Events">
        <div className="flex flex-wrap items-center gap-2">
          <Button
            variant="ghost"
            onClick={copyLocalSessionEvents}
            disabled={d.local_session_events.length === 0}
          >
            Copy diagnostics
          </Button>
          {copyState === "copied" && <span className="text-sm text-text-muted">Copied</span>}
          {copyState === "error" && <span className="copy-error">Copy failed</span>}
        </div>
        {d.local_session_events.length === 0 ? (
          <p className="text-sm text-text-muted">No local session events recorded.</p>
        ) : (
          <div className="diagnostics-events" aria-label="Local session events">
            {d.local_session_events.slice().reverse().map((event) => (
              <div className="diagnostics-event" key={`${event.sequence}-${event.kind}-${event.hud_state}`}>
                <div>
                  <code>#{event.sequence}</code>{" "}
                  <code>{event.kind}</code>{" "}
                  <code>{event.hud_state}</code>
                </div>
                <div className="muted">
                  text {event.text_present ? "present" : "none"}
                  {event.error_code ? ` · error ${event.error_code}` : ""}
                  {event.message ? ` · message ${event.message}` : ""}
                  {event.endpoint_host ? ` · host ${event.endpoint_host}` : ""}
                  {event.dropped_audio_level_events
                    ? ` · dropped levels ${event.dropped_audio_level_events}`
                    : ""}
                </div>
                {event.text ? (
                  <div className="diagnostics-event-text">
                    <code>{event.text}</code>
                  </div>
                ) : null}
                {event.active_context ? (
                  <ActiveContextView ctx={event.active_context} />
                ) : null}
              </div>
            ))}
          </div>
        )}
      </Card>

      {d.native_insertion_diagnostics_available && (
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

      {d.desktop_integration_available && (
        <>
          <Card title="macOS Integration">
            <Field label="Menu bar">{boolBadge(d.menu_bar_available)}</Field>
            <Field label="Listening">
              <code>{d.listening_paused ? "paused" : "active"}</code>
            </Field>
            <Field label="Launch at login">
              {boolBadge(d.launch_at_login_enabled)}
            </Field>
            <Field label="Launch remediation">
              <code>{d.launch_at_login_remediation}</code>
            </Field>
          </Card>

          {d.insertion_path_diagnostics_available && <Card title="macOS Insertion">
            <Field label="Path">
              <code>{d.insertion_path}</code>
            </Field>
            <Field label="Status">
              <code>{d.insertion_status}</code>
            </Field>
            <Field label="Error">
              <code>{d.insertion_error_code ?? "none"}</code>
            </Field>
            <Field label="Clipboard snapshots">
              <code>{d.insertion_clipboard_snapshots_saved}</code>
            </Field>
            <Field label="Clipboard restores">
              <code>{d.insertion_clipboard_restores_completed}</code>
            </Field>
          </Card>}
        </>
      )}
    </>
  );
}
