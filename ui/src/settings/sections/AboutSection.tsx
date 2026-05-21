import { useEffect, useState } from "react";
import { getName, getVersion } from "@tauri-apps/api/app";
import { setDeveloperMode } from "../../lib/api";
import type { UiSettings } from "../../lib/types";
import { Card, Section, SettingRow, Toggle } from "../components";
import { FOCUS_IDS } from "../registry";
import { useT } from "../../i18n";

export function AboutSection(props: {
  settings: UiSettings;
  onSettingsChanged: (updated: UiSettings) => void;
}) {
  const { settings, onSettingsChanged } = props;
  const t = useT();
  const [name, setName] = useState<string>("Nyvox");
  const [version, setVersion] = useState<string>("…");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    getName()
      .then(setName)
      .catch(() => setName("Nyvox"));
    getVersion()
      .then(setVersion)
      .catch(() => setVersion("unknown"));
  }, []);

  async function toggleDeveloper(enabled: boolean) {
    setBusy(true);
    try {
      onSettingsChanged(await setDeveloperMode(enabled));
    } finally {
      setBusy(false);
    }
  }

  const platformLabel =
    settings.platform === "macos"
      ? "macOS"
      : settings.platform === "windows"
        ? "Windows"
        : settings.platform;

  return (
    <Section title={t("about.section.title")} description={t("about.section.desc")}>
      <Card title={name}>
        <SettingRow label={t("about.version.label")} control={<code>{version}</code>} />
        <SettingRow
          label={t("about.platform.label")}
          control={<span className="text-sm text-text">{platformLabel}</span>}
        />
        <SettingRow
          label={t("about.provider.label")}
          control={<span className="text-sm text-text-muted">{t("about.provider.value")}</span>}
        />
      </Card>

      <Card title={t("about.advanced.title")}>
        <SettingRow
          label={t("about.developer.label")}
          hint={t("about.developer.hint")}
          control={
            <Toggle
              id={FOCUS_IDS.developerMode}
              checked={settings.developer_mode}
              disabled={busy}
              aria-label={t("about.developer.label")}
              onChange={toggleDeveloper}
              label={settings.developer_mode ? t("about.developer.on") : t("about.developer.off")}
            />
          }
        />
      </Card>
    </Section>
  );
}
