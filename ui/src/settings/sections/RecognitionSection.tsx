import type { Loadable, UiDiagnostics, UiSettings } from "../../lib/types";
import { Card, Field, Section, StatusBadge } from "../components";
import { RecognitionForm } from "../RecognitionForm";

function diag<T>(
  d: Loadable<UiDiagnostics>,
  pick: (v: UiDiagnostics) => T,
  render: (v: T) => React.ReactNode,
) {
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
    <Section title="Recognition" description="設定相容於 OpenAI 格式的語音辨識服務。">
      <Card title="Setup">
        <RecognitionForm settings={settings} credentialPresent={present} onSaved={onSaved} />
      </Card>

      {settings.developer_mode && (
        <Card title="Credential & profile (developer)">
          <Field label="Credential source">
            {diag(
              diagnostics,
              (v) => ({ source: v.credential_source, present: v.credential_present }),
              ({ source, present }) => (
                <StatusBadge state={present ? "ok" : "bad"}>{source}</StatusBadge>
              ),
            )}
          </Field>
          <Field
            label="Resolved capability"
            hint="目前 endpoint/model 解析出的能力（unknown 表示未解析或設定已變更）。"
          >
            <code>{settings.profile.capability_label}</code>
          </Field>
          <Field label="Realtime shape">
            <code>{settings.profile.realtime_shape}</code>
          </Field>
          <Field label="Profile fresh">
            {diag(
              diagnostics,
              (v) => !v.profile_stale,
              (fresh) => <StatusBadge state={fresh ? "ok" : "warn"}>{fresh ? "fresh" : "stale"}</StatusBadge>,
            )}
          </Field>
          <Field label="Upload encoder">
            {diag(diagnostics, (v) => v.selected_upload_encoder, (v) => <code>{v}</code>)}
          </Field>
          <Field label="Model used">
            {diag(diagnostics, (v) => v.model, (v) => <code>{v}</code>)}
          </Field>
        </Card>
      )}
    </Section>
  );
}
