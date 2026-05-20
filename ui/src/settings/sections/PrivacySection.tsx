import type { Loadable, UiDiagnostics, UiSettings } from "../../lib/types";
import { Card, Field, Section, StatusBadge } from "../components";

export function PrivacySection(props: {
  settings: UiSettings;
  diagnostics: Loadable<UiDiagnostics>;
}) {
  const { settings, diagnostics } = props;
  const host =
    settings.endpoint_host ||
    (diagnostics.status === "ready" ? diagnostics.value.endpoint_host : "");

  return (
    <Section
      title="Privacy"
      description="了解您的語音資料與 API 金鑰的安全防護機制。"
    >
      <Card title="Remote recognition disclosure">
        <Field label="Acknowledged">
          <StatusBadge state={settings.remote_disclosure_acknowledged ? "ok" : "warn"}>
            {settings.remote_disclosure_acknowledged ? "yes" : "required"}
          </StatusBadge>
        </Field>
        <Field label="Audio sent to" hint="進行語音辨識的伺服器。">
          <code>{host || "—"}</code>
        </Field>
      </Card>

      <Card title="Data handling">
        <Field label="Raw-audio retention" hint="語音辨識後即刻丟棄音訊。">
          <StatusBadge state={settings.raw_audio_retention === "off" ? "ok" : "warn"}>
            {settings.raw_audio_retention}
          </StatusBadge>
        </Field>
        <Field label="API keys">儲存於 {settings.credential_store_label}</Field>
        <Field label="Diagnostics policy" hint="診斷資訊不含音訊或敏感內容。">
          privacy-preserving
        </Field>
      </Card>
    </Section>
  );
}
