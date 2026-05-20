import type { UiSettings } from "../../lib/types";
import { Card, Field, Section, StatusBadge } from "../components";

export function OutputSection(props: { settings: UiSettings }) {
  const { settings } = props;
  return (
    <Section
      title="Output"
      description="辨識完成後文字如何送到使用中的應用程式。"
    >
      <Card title="Mode">
        <Field label="Output mode">
          <code>{settings.output_mode}</code>
        </Field>
        <Field label="auto-insert" hint="透過平台 adapter 插入；失敗時 HUD 提供 copy/retry。">
          {settings.output_mode === "auto-insert" ? (
            <StatusBadge state="ok">active</StatusBadge>
          ) : (
            <StatusBadge state="unknown">inactive</StatusBadge>
          )}
        </Field>
        <Field label="clipboard-only" hint="只複製到剪貼簿，不嘗試插入。">
          {settings.output_mode === "clipboard-only" ? (
            <StatusBadge state="ok">active</StatusBadge>
          ) : (
            <StatusBadge state="unknown">inactive</StatusBadge>
          )}
        </Field>
      </Card>

      <Card title="Insertion behavior (macOS)">
        <Field label="Primary path">CGEvent Unicode keyboard event</Field>
        <Field label="Fallback" hint="需使用者在 HUD 救援卡上明確觸發。">
          pasteboard + ⌘V（save/restore clipboard）
        </Field>
        <Field label="Target changed" hint="避免插入到非預期的視窗。">
          改走 HUD copy/retry，不靜默插入
        </Field>
        <Field label="Secure input field">偵測到時中止自動插入，保留文字</Field>
      </Card>
    </Section>
  );
}
