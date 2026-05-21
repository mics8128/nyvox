import { useState } from "react";
import { restartOnboarding, saveLocale, setLaunchAtLogin, setListeningPaused } from "../../lib/api";
import type { Loadable, UiDiagnostics, UiSettings } from "../../lib/types";
import { Card, Field, Section, StatusBadge } from "../components";
import { LOCALE_NAMES, LOCALES, useT } from "../../i18n";

export function GeneralSection(props: {
  settings: UiSettings;
  diagnostics: Loadable<UiDiagnostics>;
  onSettingsChanged: (updated: UiSettings) => void;
}) {
  const { settings, diagnostics, onSettingsChanged } = props;
  const t = useT();
  const [busy, setBusy] = useState(false);

  async function changeLocale(locale: string) {
    if (locale === settings.locale || busy) return;
    setBusy(true);
    try {
      onSettingsChanged(await saveLocale(locale));
    } finally {
      setBusy(false);
    }
  }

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
    <Section title={t("general.section.title")} description={t("general.section.desc")}>
      <Card title={t("language.label")}>
        <Field label={t("language.label")} hint={t("language.hint")}>
          <select
            value={settings.locale}
            disabled={busy}
            onChange={(e) => changeLocale(e.currentTarget.value)}
          >
            <option value="system">{t("language.system")}</option>
            {LOCALES.map((loc) => (
              <option key={loc} value={loc}>
                {LOCALE_NAMES[loc]}
              </option>
            ))}
          </select>
        </Field>
      </Card>

      <Card title={t("general.status.title")}>
        <Field label={t("general.ready.label")} hint={t("general.ready.hint")}>
          {ready === null ? (
            <StatusBadge state="unknown" />
          ) : (
            <StatusBadge state={ready ? "ok" : "warn"}>
              {ready ? t("general.ready.ok") : t("general.ready.needsSetup")}
            </StatusBadge>
          )}
        </Field>
        <Field label={t("general.setup.label")} hint={t("general.setup.hint")}>
          <button className="ghost" onClick={reonboard} disabled={busy}>
            {busy ? t("general.setup.opening") : t("general.setup.button")}
          </button>
        </Field>
      </Card>

      <Card title={t("general.hotkey.title")}>
        <Field label={t("general.hotkey.activation")}>{settings.activation_mode}</Field>
        <Field label={t("general.hotkey.key")}>{settings.hotkey_binding_label || settings.hotkey}</Field>
      </Card>

      {settings.desktop_integration_available && (
        <Card title={t("general.macos.title")}>
          <Field label={t("general.menubar.label")}>
            <StatusBadge state={settings.listening_paused ? "warn" : "ok"}>
              {settings.listening_paused ? t("general.state.paused") : t("general.state.listening")}
            </StatusBadge>
          </Field>
          <Field label={t("general.listening.label")}>
            <button
              className="ghost"
              onClick={() => toggleListeningPaused(!settings.listening_paused)}
              disabled={busy}
            >
              {settings.listening_paused ? t("general.listening.resume") : t("general.listening.pause")}
            </button>
          </Field>
          <Field label={t("general.launch.label")}>
            <label className="toggle-row">
              <input
                type="checkbox"
                checked={settings.launch_at_login}
                disabled={busy}
                onChange={(event) => toggleLaunchAtLogin(event.currentTarget.checked)}
              />
              <span>{settings.launch_at_login ? t("general.state.enabled") : t("general.state.disabled")}</span>
            </label>
          </Field>
        </Card>
      )}
    </Section>
  );
}
