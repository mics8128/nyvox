import { useEffect, useState } from "react";
import { getName, getVersion } from "@tauri-apps/api/app";
import { setDeveloperMode } from "../../lib/api";
import type { UiSettings } from "../../lib/types";
import { Card, Field, Section } from "../components";

export function AboutSection(props: {
  settings: UiSettings;
  onSettingsChanged: (updated: UiSettings) => void;
}) {
  const { settings, onSettingsChanged } = props;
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

  return (
    <Section title="About" description="Nyvox 版本與進階選項。">
      <Card title={name}>
        <Field label="Version">
          <code>{version}</code>
        </Field>
        <Field label="Platform">macOS（Windows 後續迭代）</Field>
        <Field label="Recognition">OpenAI-compatible cloud STT（MVP）</Field>
      </Card>

      <Card title="Advanced">
        <Field label="Developer mode" hint="顯示診斷與進階實作資訊。一般使用不需要開啟。">
          <label className="check">
            <input
              type="checkbox"
              checked={settings.developer_mode}
              disabled={busy}
              onChange={(e) => toggleDeveloper(e.currentTarget.checked)}
            />
            {settings.developer_mode ? "已開啟" : "關閉"}
          </label>
        </Field>
      </Card>
    </Section>
  );
}
