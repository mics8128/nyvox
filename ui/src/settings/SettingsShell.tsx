import { useState } from "react";
import type { Loadable, UiDiagnostics, UiSettings } from "../lib/types";
import { GeneralSection } from "./sections/GeneralSection";
import { RecognitionSection } from "./sections/RecognitionSection";
import { InputSection } from "./sections/InputSection";
import { OutputSection } from "./sections/OutputSection";
import { PrivacySection } from "./sections/PrivacySection";
import { DiagnosticsSection } from "./sections/DiagnosticsSection";
import { AboutSection } from "./sections/AboutSection";

type SectionId =
  | "general"
  | "recognition"
  | "input"
  | "output"
  | "privacy"
  | "diagnostics"
  | "about";

export function SettingsShell(props: {
  settings: UiSettings;
  diagnostics: Loadable<UiDiagnostics>;
  onReloadDiagnostics: () => void;
  onSettingsChanged: (updated: UiSettings) => void;
}) {
  const { settings, diagnostics, onReloadDiagnostics, onSettingsChanged } = props;
  const [selected, setSelected] = useState<SectionId>("general");

  // Diagnostics is an advanced surface — only listed under developer mode.
  const nav: { id: SectionId; label: string }[] = [
    { id: "general", label: "General" },
    { id: "recognition", label: "Provider" },
    { id: "input", label: "Input" },
    { id: "output", label: "Output" },
    { id: "privacy", label: "Privacy" },
    ...(settings.developer_mode
      ? [{ id: "diagnostics" as const, label: "Diagnostics" }]
      : []),
    { id: "about", label: "About" },
  ];

  // If developer mode was just turned off while Diagnostics was open, fall back.
  const active = selected === "diagnostics" && !settings.developer_mode ? "general" : selected;

  return (
    <div className="shell">
      <nav className="sidebar" aria-label="Settings sections">
        <div className="brand">Nyvox</div>
        <ul>
          {nav.map((item) => (
            <li key={item.id}>
              <button
                className={active === item.id ? "nav-item active" : "nav-item"}
                aria-current={active === item.id ? "page" : undefined}
                onClick={() => setSelected(item.id)}
              >
                {item.label}
              </button>
            </li>
          ))}
        </ul>
      </nav>

      <main className="content">
        {active === "general" && (
          <GeneralSection
            settings={settings}
            diagnostics={diagnostics}
            onSettingsChanged={onSettingsChanged}
          />
        )}
        {active === "recognition" && (
          <RecognitionSection
            settings={settings}
            diagnostics={diagnostics}
            onSaved={(updated) => {
              onSettingsChanged(updated);
              onReloadDiagnostics();
            }}
          />
        )}
        {active === "input" && (
          <InputSection
            settings={settings}
            onSettingsChange={(updated) => {
              onSettingsChanged(updated);
              onReloadDiagnostics();
            }}
          />
        )}
        {active === "output" && <OutputSection settings={settings} />}
        {active === "privacy" && (
          <PrivacySection settings={settings} diagnostics={diagnostics} />
        )}
        {active === "diagnostics" && settings.developer_mode && (
          <DiagnosticsSection diagnostics={diagnostics} onReload={onReloadDiagnostics} />
        )}
        {active === "about" && (
          <AboutSection settings={settings} onSettingsChanged={onSettingsChanged} />
        )}
      </main>
    </div>
  );
}
