import type { Loadable, UiDiagnostics, UiSettings } from "../../lib/types";
import { Card, Field, Section, StatusBadge } from "../components";
import { useT } from "../../i18n";

export function PrivacySection(props: {
  settings: UiSettings;
  diagnostics: Loadable<UiDiagnostics>;
}) {
  const { settings, diagnostics } = props;
  const t = useT();
  const host =
    settings.endpoint_host ||
    (diagnostics.status === "ready" ? diagnostics.value.endpoint_host : "");

  return (
    <Section title={t("privacy.section.title")} description={t("privacy.section.desc")}>
      <Card title={t("privacy.disclosure.title")}>
        <Field label={t("privacy.acknowledged.label")}>
          <StatusBadge state={settings.remote_disclosure_acknowledged ? "ok" : "warn"}>
            {settings.remote_disclosure_acknowledged
              ? t("privacy.acknowledged.yes")
              : t("privacy.acknowledged.required")}
          </StatusBadge>
        </Field>
        <Field label={t("privacy.audioSentTo.label")} hint={t("privacy.audioSentTo.hint")}>
          <code>{host || "—"}</code>
        </Field>
      </Card>

      <Card title={t("privacy.dataHandling.title")}>
        <Field label={t("privacy.retention.label")} hint={t("privacy.retention.hint")}>
          <StatusBadge state={settings.raw_audio_retention === "off" ? "ok" : "warn"}>
            {settings.raw_audio_retention}
          </StatusBadge>
        </Field>
        <Field label={t("privacy.apiKeys.label")}>
          {t("privacy.apiKeys.value", { store: settings.credential_store_label })}
        </Field>
        <Field label={t("privacy.diagnostics.label")} hint={t("privacy.diagnostics.hint")}>
          {t("privacy.diagnostics.value")}
        </Field>
      </Card>
    </Section>
  );
}
