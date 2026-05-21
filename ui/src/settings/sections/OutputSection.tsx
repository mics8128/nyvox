import type { UiSettings } from "../../lib/types";
import { Card, Field, Section, StatusBadge } from "../components";
import { useT } from "../../i18n";

export function OutputSection(props: { settings: UiSettings }) {
  const { settings } = props;
  const t = useT();
  return (
    <Section title={t("output.section.title")} description={t("output.section.desc")}>
      <Card title={t("output.mode.title")}>
        <Field label={t("output.behavior.label")}>{t("output.behavior.value")}</Field>
        <Field label={t("output.directInsert.label")} hint={t("output.directInsert.hint")}>
          <StatusBadge state="ok">{t("output.badge.primary")}</StatusBadge>
        </Field>
        <Field label={t("output.clipboard.label")} hint={t("output.clipboard.hint")}>
          <StatusBadge state="unknown">{t("output.badge.recovery")}</StatusBadge>
        </Field>
      </Card>

      {settings.developer_mode && (
        <Card title={t("output.dev.title")}>
          <Field label={t("output.dev.primaryPath.label")}>{t("output.dev.primaryPath.value")}</Field>
          <Field label={t("output.dev.fallback.label")} hint={t("output.dev.fallback.hint")}>
            {t("output.dev.fallback.value")}
          </Field>
          <Field label={t("output.dev.targetChanged.label")} hint={t("output.dev.targetChanged.hint")}>
            {t("output.dev.targetChanged.value")}
          </Field>
          <Field label={t("output.dev.secureField.label")}>{t("output.dev.secureField.value")}</Field>
        </Card>
      )}
    </Section>
  );
}
