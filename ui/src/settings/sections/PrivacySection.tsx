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
      description="MVP 為雲端辨識；音訊會離開本機。以下說明資料流向。"
    >
      <Card title="Remote recognition disclosure">
        <Field label="Acknowledged">
          <StatusBadge state={settings.remote_disclosure_acknowledged ? "ok" : "warn"}>
            {settings.remote_disclosure_acknowledged ? "yes" : "required"}
          </StatusBadge>
        </Field>
        <Field label="Audio sent to" hint="辨識用 endpoint host。">
          <code>{host || "—"}</code>
        </Field>
      </Card>

      <Card title="Data handling">
        <Field label="Raw-audio retention" hint="預設不保存原始音訊。">
          <StatusBadge state={settings.raw_audio_retention === "off" ? "ok" : "warn"}>
            {settings.raw_audio_retention}
          </StatusBadge>
        </Field>
        <Field label="API keys">儲存於 {settings.credential_store_label}</Field>
        <Field label="Diagnostics policy" hint="診斷不含原始音訊、API key 或目標應用內文。">
          privacy-preserving
        </Field>
      </Card>
    </Section>
  );
}
