import { useState } from "react";
import { saveActivationMode } from "../../lib/api";
import type { UiSettings } from "../../lib/types";
import { Card, Field, Section } from "../components";

export function InputSection(props: {
  settings: UiSettings;
  onSettingsChanged: (updated: UiSettings) => void;
}) {
  const { settings, onSettingsChanged } = props;
  const [busy, setBusy] = useState(false);

  async function changeMode(mode: "push-to-talk" | "toggle") {
    if (mode === settings.activation_mode || busy) return;
    setBusy(true);
    try {
      onSettingsChanged(await saveActivationMode(mode));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Section title="Input" description="設定啟動方式與快捷鍵。">
      <Card title="Hotkey">
        <Field label="Activation mode" hint="按住說話（push-to-talk）或按一下開始、再按停止（toggle）。">
          <select
            value={settings.activation_mode}
            disabled={busy}
            onChange={(e) => changeMode(e.currentTarget.value as "push-to-talk" | "toggle")}
          >
            <option value="push-to-talk">push-to-talk</option>
            <option value="toggle">toggle</option>
          </select>
        </Field>
        <Field label="Key" hint="啟動語音輸入的快捷鍵組。">
          <code>{settings.hotkey}</code>
        </Field>
      </Card>

      {settings.developer_mode && (
        <Card title="Capture (developer)">
          <Field label="Max duration">60s</Field>
          <Field label="VAD silence" hint="無聲自動中斷並辨識的判定時間。">
            700ms
          </Field>
          <Field label="Microphone device" hint="目前使用系統預設麥克風。">
            system default
          </Field>
        </Card>
      )}
    </Section>
  );
}
