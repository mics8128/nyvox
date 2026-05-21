import { useState } from "react";
import { restartOnboarding, setLaunchAtLogin, setListeningPaused } from "../../lib/api";
import type { Loadable, UiDiagnostics, UiSettings } from "../../lib/types";
import { Card, Field, Section, StatusBadge } from "../components";

export function GeneralSection(props: {
  settings: UiSettings;
  diagnostics: Loadable<UiDiagnostics>;
  onSettingsChanged: (updated: UiSettings) => void;
}) {
  const { settings, diagnostics, onSettingsChanged } = props;
  const [busy, setBusy] = useState(false);

  async function reonboard() {
    setBusy(true);
    try {
      onSettingsChanged(await restartOnboarding());
    } finally {
      setBusy(false);
    }
  }

  async function toggleLaunchAtLogin(enabled: boolean) {
    setBusy(true);
    try {
      onSettingsChanged(await setLaunchAtLogin(enabled));
    } finally {
      setBusy(false);
    }
  }

  async function toggleListeningPaused(paused: boolean) {
    setBusy(true);
    try {
      onSettingsChanged(await setListeningPaused(paused));
    } finally {
      setBusy(false);
    }
  }

  const ready =
    diagnostics.status === "ready"
      ? diagnostics.value.microphone_ready &&
        diagnostics.value.accessibility_ready &&
        diagnostics.value.input_monitoring_ready &&
        diagnostics.value.credential_present
      : null;

  return (
    <Section
      title="General"
      description="檢視目前狀態，並使用快捷鍵啟動語音輸入。"
    >
      <Card title="Status">
        <Field label="Ready to dictate" hint="確認麥克風、權限與辨識憑證已就緒。">
          {ready === null ? (
            <StatusBadge state="unknown" />
          ) : (
            <StatusBadge state={ready ? "ok" : "warn"}>{ready ? "ready" : "needs setup"}</StatusBadge>
          )}
        </Field>
        <Field label="Setup wizard" hint="重新執行設定流程以設定權限與服務。">
          <button className="ghost" onClick={reonboard} disabled={busy}>
            {busy ? "開啟中…" : "重新執行設定精靈"}
          </button>
        </Field>
      </Card>

      <Card title="Hotkey">
        <Field label="Activation">{settings.activation_mode}</Field>
        <Field label="Key">{settings.hotkey_binding_label || settings.hotkey}</Field>
      </Card>

      {settings.desktop_integration_available && (
        <Card title="macOS Integration">
          <Field label="Menu bar">
            <StatusBadge state={settings.listening_paused ? "warn" : "ok"}>
              {settings.listening_paused ? "paused" : "listening"}
            </StatusBadge>
          </Field>
          <Field label="Listening">
            <button
              className="ghost"
              onClick={() => toggleListeningPaused(!settings.listening_paused)}
              disabled={busy}
            >
              {settings.listening_paused ? "Resume Listening" : "Pause Listening"}
            </button>
          </Field>
          <Field label="Launch at login">
            <label className="toggle-row">
              <input
                type="checkbox"
                checked={settings.launch_at_login}
                disabled={busy}
                onChange={(event) => toggleLaunchAtLogin(event.currentTarget.checked)}
              />
              <span>{settings.launch_at_login ? "enabled" : "disabled"}</span>
            </label>
          </Field>
        </Card>
      )}
    </Section>
  );
}
