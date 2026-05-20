import { useEffect, useState } from "react";
import { getName, getVersion } from "@tauri-apps/api/app";
import { Card, Field, Section } from "../components";

export function AboutSection() {
  const [name, setName] = useState<string>("Nyvox");
  const [version, setVersion] = useState<string>("…");

  useEffect(() => {
    getName()
      .then(setName)
      .catch(() => setName("Nyvox"));
    getVersion()
      .then(setVersion)
      .catch(() => setVersion("unknown"));
  }, []);

  return (
    <Section title="About" description="Nyvox 版本與目前平台支援。">
      <Card title={name}>
        <Field label="Version">
          <code>{version}</code>
        </Field>
        <Field label="Platform">macOS（Windows 後續迭代）</Field>
        <Field label="Recognition">OpenAI-compatible cloud STT（MVP）</Field>
      </Card>
    </Section>
  );
}
