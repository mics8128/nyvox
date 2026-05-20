import type { Loadable, UiDiagnostics, UiSettings } from "../../lib/types";
import { Card, Field, Section, StatusBadge } from "../components";
import { RecognitionForm } from "../RecognitionForm";

function diag<T>(d: Loadable<UiDiagnostics>, pick: (v: UiDiagnostics) => T, render: (v: T) => React.ReactNode) {
  if (d.status === "loading") return <StatusBadge state="unknown">loading</StatusBadge>;
  if (d.status === "error") return <StatusBadge state="bad">error</StatusBadge>;
  return render(pick(d.value));
}

export function RecognitionSection(props: {
  settings: UiSettings;
  diagnostics: Loadable<UiDiagnostics>;
  onSaved: (updated: UiSettings) => void;
}) {
  const { settings, diagnostics, onSaved } = props;
  const present = diagnostics.status === "ready" ? diagnostics.value.credential_present : false;
  return (
    <Section
      title="Recognition"
      description="配置相容於 OpenAI 格式的語音辨識服務。"
    >
      <Card title="Setup">
        <RecognitionForm settings={settings} credentialPresent={present} onSaved={onSaved} />
        <Field label="Host" hint="目前所設定的伺服器網域。">
          <code>{settings.endpoint_host}</code>
        </Field>
        <Field label="Language profile">{settings.language_profile}</Field>
      </Card>

      <Card title="Credential & capability">
        <Field label="Credential source">
          {diag(
            diagnostics,
            (v) => ({ source: v.credential_source, present: v.credential_present }),
            ({ source, present }) => (
              <StatusBadge state={present ? "ok" : "bad"}>{source}</StatusBadge>
            ),
          )}
        </Field>
        <Field label="Provider capability">
          {diag(diagnostics, (v) => v.provider_capability, (v) => <code>{v}</code>)}
        </Field>
        <Field label="Upload encoder">
          {diag(diagnostics, (v) => v.selected_upload_encoder, (v) => <code>{v}</code>)}
        </Field>
        <Field label="Partial transcripts" hint="即時顯示辨識過程的文字。">
          <StatusBadge state={settings.partial_transcripts ? "ok" : "warn"}>
            {settings.partial_transcripts ? "enabled" : "disabled"}
          </StatusBadge>
        </Field>
      </Card>
    </Section>
  );
}
