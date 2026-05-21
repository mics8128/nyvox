import { useState } from "react";
import {
  restartOnboarding,
  saveLocale,
  saveTheme,
  setLaunchAtLogin,
  setListeningPaused,
} from "../../lib/api";
import type { Loadable, UiDiagnostics, UiSettings } from "../../lib/types";
import {
  Button,
  Card,
  SegmentedControl,
  Select,
  SelectItem,
  Section,
  SettingRow,
  StatusBadge,
  Toggle,
} from "../components";
import { FOCUS_IDS } from "../registry";
import { normalizePreference, type ThemePreference } from "../../lib/theme";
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

  async function changeTheme(theme: ThemePreference) {
    if (theme === settings.theme || busy) return;
    setBusy(true);
    try {
      onSettingsChanged(await saveTheme(theme));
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
  const shortcut = settings.hotkey_binding_label || settings.hotkey;

  return (
    <Section title={t("general.section.title")} description={t("general.section.desc")}>
      {/* Status-first: the dashboard answers "am I ready, and how do I start?" */}
      <Card title={t("general.status.title")}>
        <SettingRow
          label={t("general.ready.label")}
          hint={t("general.ready.hint")}
          status={
            ready === null ? (
              <StatusBadge state="unknown" />
            ) : (
              <StatusBadge state={ready ? "ok" : "warn"}>
                {ready ? t("general.ready.ok") : t("general.ready.needsSetup")}
              </StatusBadge>
            )
          }
        />
        <SettingRow
          label={t("general.hotkey.title")}
          hint={t("general.ready.howto", { hotkey: shortcut })}
          control={<code>{shortcut}</code>}
        />
        <SettingRow
          label={t("general.setup.label")}
          hint={t("general.setup.hint")}
          control={
            <Button variant="ghost" onClick={reonboard} disabled={busy}>
              {busy ? t("general.setup.opening") : t("general.setup.button")}
            </Button>
          }
        />
      </Card>

      <Card title={t("general.display.title")}>
        <SettingRow
          label={t("language.label")}
          hint={t("language.hint")}
          htmlFor={FOCUS_IDS.language}
          control={
            <div className="w-48 max-[520px]:w-full">
              <Select
                id={FOCUS_IDS.language}
                value={settings.locale}
                disabled={busy}
                aria-label={t("language.label")}
                onValueChange={changeLocale}
              >
                <SelectItem value="system">{t("language.system")}</SelectItem>
                {LOCALES.map((loc) => (
                  <SelectItem key={loc} value={loc}>
                    {LOCALE_NAMES[loc]}
                  </SelectItem>
                ))}
              </Select>
            </div>
          }
        />
        <SettingRow
          label={t("theme.label")}
          hint={t("theme.hint")}
          control={
            <SegmentedControl<ThemePreference>
              id={FOCUS_IDS.theme}
              aria-label={t("theme.label")}
              disabled={busy}
              value={normalizePreference(settings.theme)}
              onChange={changeTheme}
              options={[
                { value: "system", label: t("theme.system") },
                { value: "light", label: t("theme.light") },
                { value: "dark", label: t("theme.dark") },
              ]}
            />
          }
        />
      </Card>

      {settings.desktop_integration_available && (
        <Card title={t("general.macos.title")}>
          <SettingRow
            label={t("general.menubar.label")}
            status={
              <StatusBadge state={settings.listening_paused ? "warn" : "ok"}>
                {settings.listening_paused
                  ? t("general.state.paused")
                  : t("general.state.listening")}
              </StatusBadge>
            }
          />
          <SettingRow
            label={t("general.listening.label")}
            control={
              <Button
                variant="ghost"
                onClick={() => toggleListeningPaused(!settings.listening_paused)}
                disabled={busy}
              >
                {settings.listening_paused
                  ? t("general.listening.resume")
                  : t("general.listening.pause")}
              </Button>
            }
          />
          <SettingRow
            label={t("general.launch.label")}
            control={
              <Toggle
                checked={settings.launch_at_login}
                disabled={busy}
                aria-label={t("general.launch.label")}
                onChange={toggleLaunchAtLogin}
                label={
                  settings.launch_at_login
                    ? t("general.state.enabled")
                    : t("general.state.disabled")
                }
              />
            }
          />
        </Card>
      )}
    </Section>
  );
}
