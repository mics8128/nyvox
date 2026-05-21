import type { Loadable, UiDiagnostics, UiSettings } from "../../lib/types";
import { Card, Field, Section, StatusBadge } from "../components";
import { RecognitionForm } from "../RecognitionForm";
import { useT, type Translate } from "../../i18n";

function diag<T>(
  d: Loadable<UiDiagnostics>,
  t: Translate,
  pick: (v: UiDiagnostics) => T,
  render: (v: T) => React.ReactNode,
) {
  if (d.status === "loading") return <StatusBadge state="unknown">{t("common.loading")}</StatusBadge>;
  if (d.status === "error") return <StatusBadge state="bad">{t("common.error")}</StatusBadge>;
  return render(pick(d.value));
}

export function RecognitionSection(props: {
  settings: UiSettings;
  diagnostics: Loadable<UiDiagnostics>;
  onSaved: (updated: UiSettings) => void;
}) {
  const { settings, diagnostics, onSaved } = props;
  const t = useT();
  const present = diagnostics.status === "ready" ? diagnostics.value.credential_present : false;

  return (
    <Section title={t("recognition.section.title")} description={t("recognition.section.desc")}>
      <Card title={t("recognition.setup.title")}>
        <RecognitionForm settings={settings} credentialPresent={present} onSaved={onSaved} />
      </Card>

      {settings.developer_mode && (
        <Card title={t("recognition.dev.title")}>
          <Field label="Credential source">
            {diag(
              diagnostics,
              t,
              (v) => ({ source: v.credential_source, present: v.credential_present }),
              ({ source, present }) => (
                <StatusBadge state={present ? "ok" : "bad"}>{source}</StatusBadge>
              ),
            )}
          </Field>
          <Field
            label="Resolved capability"
            hint={t("recognition.dev.capability.hint")}
          >
            <code>{settings.profile.capability_label}</code>
          </Field>
          <Field label="Realtime shape">
            <code>{settings.profile.realtime_shape}</code>
          </Field>
          <Field label={t("recognition.dev.profileFresh")}>
            {diag(
              diagnostics,
              t,
              (v) => !v.profile_stale,
              (fresh) => (
                <StatusBadge state={fresh ? "ok" : "warn"}>
                  {fresh ? t("recognition.state.fresh") : t("recognition.state.stale")}
                </StatusBadge>
              ),
            )}
          </Field>
          <Field label="Upload encoder">
            {diag(diagnostics, t, (v) => v.selected_upload_encoder, (v) => <code>{v}</code>)}
          </Field>
          <Field label="Model used">
            {diag(diagnostics, t, (v) => v.model, (v) => <code>{v}</code>)}
          </Field>
        </Card>
      )}
    </Section>
  );
}
