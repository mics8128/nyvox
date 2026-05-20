import type { UiSettings } from "../../lib/types";
import { Card, Field, Section, StatusBadge } from "../components";

export function OutputSection(props: { settings: UiSettings }) {
  const { settings } = props;
  return (
    <Section
      title="Output"
      description="設定辨識後文字的輸出方式與插入行為。"
    >
      <Card title="Mode">
        <Field label="Output mode">
          <code>{settings.output_mode}</code>
        </Field>
        <Field label="auto-insert" hint="自動插入游標處，失敗時可手動複製或重試。">
          {settings.output_mode === "auto-insert" ? (
            <StatusBadge state="ok">active</StatusBadge>
          ) : (
            <StatusBadge state="unknown">inactive</StatusBadge>
          )}
        </Field>
        <Field label="clipboard-only" hint="僅複製至剪貼簿，不進行自動輸入。">
          {settings.output_mode === "clipboard-only" ? (
            <StatusBadge state="ok">active</StatusBadge>
          ) : (
            <StatusBadge state="unknown">inactive</StatusBadge>
          )}
        </Field>
      </Card>

      {settings.developer_mode && (
        <Card title="Insertion behavior (developer · macOS)">
          <Field label="Primary path">CGEvent Unicode keyboard event</Field>
          <Field label="Fallback" hint="自動插入失敗時，於 HUD 提示手動觸發。">
            pasteboard + ⌘V（save/restore clipboard）
          </Field>
          <Field label="Target changed" hint="切換視窗時中止自動輸入，以防寫入錯誤程式。">
            改走 HUD copy/retry，不靜默插入
          </Field>
          <Field label="Secure input field">偵測到時中止自動插入，保留文字</Field>
        </Card>
      )}
    </Section>
  );
}
