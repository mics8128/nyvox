import type { Loadable, UiDiagnostics, UiSettings } from "../../lib/types";
import { Card, Field, Section, StatusBadge } from "../components";

export function GeneralSection(props: {
  settings: UiSettings;
  diagnostics: Loadable<UiDiagnostics>;
}) {
  const { settings, diagnostics } = props;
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
      description="Nyvox 目前的整體狀態。按下熱鍵即可在游標位置進行語音輸入。"
    >
      <Card title="Status">
        <Field label="Onboarding">
          <StatusBadge state={settings.onboarding_complete ? "ok" : "warn"}>
            {settings.onboarding_complete ? "complete" : "pending"}
          </StatusBadge>
        </Field>
        <Field label="Remote disclosure">
          <StatusBadge state={settings.remote_disclosure_acknowledged ? "ok" : "warn"}>
            {settings.remote_disclosure_acknowledged ? "acknowledged" : "required"}
          </StatusBadge>
        </Field>
        <Field label="Ready to dictate" hint="麥克風、權限與憑證皆就緒時為 ready。">
          {ready === null ? (
            <StatusBadge state="unknown" />
          ) : (
            <StatusBadge state={ready ? "ok" : "warn"}>{ready ? "ready" : "needs setup"}</StatusBadge>
          )}
        </Field>
      </Card>

      <Card title="Hotkey">
        <Field label="Activation">{settings.activation_mode}</Field>
        <Field label="Key">{settings.hotkey}</Field>
      </Card>
    </Section>
  );
}
