import type { UiSettings } from "../../lib/types";
import { Card, Field, Section } from "../components";

export function InputSection(props: { settings: UiSettings }) {
  const { settings } = props;
  return (
    <Section
      title="Input"
      description="檢視啟動熱鍵與音訊擷取相關設定。"
    >
      <Card title="Hotkey">
        <Field label="Activation mode">{settings.activation_mode}</Field>
        <Field label="Key" hint="啟動語音輸入的快捷鍵組。">
          <code>{settings.hotkey}</code>
        </Field>
      </Card>

      <Card title="Capture">
        <Field label="Max duration">60s</Field>
        <Field label="VAD silence" hint="無聲自動中斷並辨識的判定時間。">
          700ms
        </Field>
        <Field label="Microphone device" hint="目前使用系統預設麥克風。">
          system default
        </Field>
      </Card>
    </Section>
  );
}
