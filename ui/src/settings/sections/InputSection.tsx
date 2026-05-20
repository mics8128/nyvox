import type { UiSettings } from "../../lib/types";
import { Card, Field, Section } from "../components";

export function InputSection(props: { settings: UiSettings }) {
  const { settings } = props;
  return (
    <Section
      title="Input"
      description="熱鍵與擷取行為。本版為唯讀顯示，編輯能力於後續版本加入。"
    >
      <Card title="Hotkey">
        <Field label="Activation mode">{settings.activation_mode}</Field>
        <Field label="Key" hint="MVP 使用組合鍵；「按住右 Option 講話」為後續支援。">
          <code>{settings.hotkey}</code>
        </Field>
      </Card>

      <Card title="Capture">
        <Field label="Max duration">60s</Field>
        <Field label="VAD silence" hint="靜音切段門檻（push-to-talk 不會因此停止 session）。">
          700ms
        </Field>
        <Field label="Microphone device" hint="裝置選擇於後續版本提供。">
          system default
        </Field>
      </Card>
    </Section>
  );
}
