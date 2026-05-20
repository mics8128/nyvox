import { useEffect, useState } from "react";

import { saveRealtimeModel } from "../../lib/api";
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
  const [realtimeModel, setRealtimeModel] = useState(settings.realtime_model);
  const [realtimeBusy, setRealtimeBusy] = useState(false);
  const [realtimeMessage, setRealtimeMessage] = useState<{
    kind: "ok" | "error";
    text: string;
  } | null>(null);

  useEffect(() => {
    setRealtimeModel(settings.realtime_model);
  }, [settings.realtime_model]);

  async function saveRealtime() {
    setRealtimeBusy(true);
    setRealtimeMessage(null);
    try {
      const updated = await saveRealtimeModel(realtimeModel);
      onSaved(updated);
      setRealtimeMessage({ kind: "ok", text: "已儲存" });
    } catch (e) {
      setRealtimeMessage({ kind: "error", text: String(e) });
    } finally {
      setRealtimeBusy(false);
    }
  }

  return (
    <Section title="Recognition" description="設定相容於 OpenAI 格式的語音辨識服務。">
      <Card title="Setup">
        <RecognitionForm settings={settings} credentialPresent={present} onSaved={onSaved} />
      </Card>

      {settings.developer_mode && (
        <Card title="Credential & capability (developer)">
          <Field label="Realtime model">
            <div className="inline-edit">
              <input
                type="text"
                value={realtimeModel}
                placeholder="留空 = 與辨識模型相同；可填 gpt-realtime-whisper 取得絲滑串流"
                onChange={(e) => {
                  setRealtimeModel(e.currentTarget.value);
                  setRealtimeMessage(null);
                }}
                spellCheck={false}
                autoCapitalize="off"
              />
              <button onClick={saveRealtime} disabled={realtimeBusy}>
                {realtimeBusy ? "儲存中…" : "儲存"}
              </button>
            </div>
            {realtimeMessage ? (
              <span className={`form-msg ${realtimeMessage.kind}`}>{realtimeMessage.text}</span>
            ) : null}
          </Field>
          <Field label="Credential source">
            {diag(
              diagnostics,
              (v) => ({ source: v.credential_source, present: v.credential_present }),
              ({ source, present }) => (
                <StatusBadge state={present ? "ok" : "bad"}>{source}</StatusBadge>
              ),
            )}
          </Field>
          <Field label="Detected capability" hint="最近一次端點掃描的結果（unknown 表示未掃描或設定已變更）。">
            <code>{settings.provider_capability}</code>
          </Field>
          <Field label="Upload encoder">
            {diag(diagnostics, (v) => v.selected_upload_encoder, (v) => <code>{v}</code>)}
          </Field>
          <Field label="Resolved realtime model">
            {diag(diagnostics, (v) => v.realtime_model, (v) => <code>{v}</code>)}
          </Field>
        </Card>
      )}
    </Section>
  );
}
