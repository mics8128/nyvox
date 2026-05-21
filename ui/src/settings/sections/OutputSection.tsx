import { useState } from "react";
import { saveAutoSpacing, saveOutputScript, savePunctuationWidth } from "../../lib/api";
import type { UiSettings } from "../../lib/types";
import { Card, Section, Select, SelectItem, SettingRow, StatusBadge, Toggle } from "../components";
import { FOCUS_IDS } from "../registry";
import { useT } from "../../i18n";

export function OutputSection(props: {
  settings: UiSettings;
  onSettingsChanged: (updated: UiSettings) => void;
}) {
  const { settings, onSettingsChanged } = props;
  const t = useT();
  const [busy, setBusy] = useState(false);

  async function changeScript(value: string) {
    if (value === settings.output_script || busy) return;
    setBusy(true);
    try {
      onSettingsChanged(await saveOutputScript(value as "off" | "traditional" | "simplified"));
    } finally {
      setBusy(false);
    }
  }

  async function toggleSpacing(enabled: boolean) {
    setBusy(true);
    try {
      onSettingsChanged(await saveAutoSpacing(enabled));
    } finally {
      setBusy(false);
    }
  }

  async function changePunctuation(value: string) {
    if (value === settings.punctuation_width || busy) return;
    setBusy(true);
    try {
      onSettingsChanged(await savePunctuationWidth(value as "off" | "full-width"));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Section title={t("output.section.title")} description={t("output.section.desc")}>
      <Card title={t("output.format.title")}>
        <SettingRow
          label={t("output.script.label")}
          hint={t("output.script.hint")}
          htmlFor={FOCUS_IDS.outputScript}
          control={
            <div className="w-44 max-[520px]:w-full">
              <Select
                id={FOCUS_IDS.outputScript}
                value={settings.output_script}
                disabled={busy}
                aria-label={t("output.script.label")}
                onValueChange={changeScript}
              >
                <SelectItem value="off">{t("output.script.off")}</SelectItem>
                <SelectItem value="traditional">{t("output.script.traditional")}</SelectItem>
                <SelectItem value="simplified">{t("output.script.simplified")}</SelectItem>
              </Select>
            </div>
          }
        />
        <SettingRow
          label={t("output.spacing.label")}
          hint={t("output.spacing.hint")}
          control={
            <Toggle
              id={FOCUS_IDS.autoSpacing}
              checked={settings.auto_spacing}
              disabled={busy}
              aria-label={t("output.spacing.label")}
              onChange={toggleSpacing}
              label={settings.auto_spacing ? t("output.state.on") : t("output.state.off")}
            />
          }
        />
        <SettingRow
          label={t("output.punctuation.label")}
          hint={t("output.punctuation.hint")}
          htmlFor={FOCUS_IDS.punctuationWidth}
          control={
            <div className="w-44 max-[520px]:w-full">
              <Select
                id={FOCUS_IDS.punctuationWidth}
                value={settings.punctuation_width}
                disabled={busy}
                aria-label={t("output.punctuation.label")}
                onValueChange={changePunctuation}
              >
                <SelectItem value="off">{t("output.punctuation.off")}</SelectItem>
                <SelectItem value="full-width">{t("output.punctuation.full")}</SelectItem>
              </Select>
            </div>
          }
        />
      </Card>

      {/* AutoInsert-first behavior (recovery via clipboard) — informational. */}
      <Card title={t("output.mode.title")}>
        <SettingRow
          label={t("output.behavior.label")}
          control={<span className="text-sm text-text">{t("output.behavior.value")}</span>}
        />
        <SettingRow
          label={t("output.directInsert.label")}
          hint={t("output.directInsert.hint")}
          status={<StatusBadge state="ok">{t("output.badge.primary")}</StatusBadge>}
        />
        <SettingRow
          label={t("output.clipboard.label")}
          hint={t("output.clipboard.hint")}
          status={<StatusBadge state="unknown">{t("output.badge.recovery")}</StatusBadge>}
        />
      </Card>

      {settings.developer_mode && (
        <Card title={t("output.dev.title")}>
          <SettingRow
            label={t("output.dev.primaryPath.label")}
            control={<code>{t("output.dev.primaryPath.value")}</code>}
          />
          <SettingRow
            label={t("output.dev.fallback.label")}
            hint={t("output.dev.fallback.hint")}
            control={<span className="text-sm text-text-muted">{t("output.dev.fallback.value")}</span>}
          />
          <SettingRow
            label={t("output.dev.targetChanged.label")}
            hint={t("output.dev.targetChanged.hint")}
            control={
              <span className="text-sm text-text-muted">{t("output.dev.targetChanged.value")}</span>
            }
          />
          <SettingRow
            label={t("output.dev.secureField.label")}
            control={<span className="text-sm text-text-muted">{t("output.dev.secureField.value")}</span>}
          />
        </Card>
      )}
    </Section>
  );
}
