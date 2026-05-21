import { useState } from "react";
import { saveShareActiveWindowTitle } from "../../lib/api";
import type { Loadable, UiDiagnostics, UiSettings } from "../../lib/types";
import { Card, Section, SettingRow, StatusBadge, Toggle } from "../components";
import { FOCUS_IDS } from "../registry";
import { useT } from "../../i18n";

export function PrivacySection(props: {
  settings: UiSettings;
  diagnostics: Loadable<UiDiagnostics>;
  onSettingsChanged: (updated: UiSettings) => void;
}) {
  const { settings, diagnostics, onSettingsChanged } = props;
  const t = useT();
  const [busy, setBusy] = useState(false);
  const host =
    settings.endpoint_host ||
    (diagnostics.status === "ready" ? diagnostics.value.endpoint_host : "");

  async function toggleTitleSharing(enabled: boolean) {
    setBusy(true);
    try {
      onSettingsChanged(await saveShareActiveWindowTitle(enabled));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Section title={t("privacy.section.title")} description={t("privacy.section.desc")}>
      <Card title={t("privacy.disclosure.title")}>
        <SettingRow
          label={t("privacy.acknowledged.label")}
          status={
            <StatusBadge state={settings.remote_disclosure_acknowledged ? "ok" : "warn"}>
              {settings.remote_disclosure_acknowledged
                ? t("privacy.acknowledged.yes")
                : t("privacy.acknowledged.required")}
            </StatusBadge>
          }
        />
        <SettingRow
          label={t("privacy.audioSentTo.label")}
          hint={t("privacy.audioSentTo.hint")}
          control={<code>{host || "—"}</code>}
        />
      </Card>

      {/* Reassurance: what is protected, before the single opt-in below. */}
      <Card title={t("privacy.dataHandling.title")}>
        <SettingRow
          label={t("privacy.retention.label")}
          hint={t("privacy.retention.hint")}
          status={
            <StatusBadge state={settings.raw_audio_retention === "off" ? "ok" : "warn"}>
              {settings.raw_audio_retention}
            </StatusBadge>
          }
        />
        <SettingRow
          label={t("privacy.apiKeys.label")}
          control={
            <span className="text-sm text-text-muted">
              {t("privacy.apiKeys.value", { store: settings.credential_store_label })}
            </span>
          }
        />
        <SettingRow
          label={t("privacy.diagnostics.label")}
          hint={t("privacy.diagnostics.hint")}
          control={<span className="text-sm text-text-muted">{t("privacy.diagnostics.value")}</span>}
        />
      </Card>

      <Card title={t("privacy.titleSharing.title")}>
        <SettingRow
          label={t("privacy.titleSharing.label")}
          hint={t("privacy.titleSharing.hint")}
          control={
            <Toggle
              id={FOCUS_IDS.titleSharing}
              checked={settings.share_active_window_title}
              disabled={busy}
              aria-label={t("privacy.titleSharing.label")}
              onChange={toggleTitleSharing}
              label={
                settings.share_active_window_title
                  ? t("privacy.titleSharing.on")
                  : t("privacy.titleSharing.off")
              }
            />
          }
        />
        <p className="text-sm text-text-muted">
          {settings.share_active_window_title
            ? t("privacy.titleSharing.stateOn")
            : t("privacy.titleSharing.stateOff")}
        </p>
      </Card>
    </Section>
  );
}
