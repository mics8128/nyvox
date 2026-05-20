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

const NAV: { id: SectionId; label: string }[] = [
  { id: "general", label: "General" },
  { id: "recognition", label: "Recognition" },
  { id: "input", label: "Input" },
  { id: "output", label: "Output" },
  { id: "privacy", label: "Privacy" },
  { id: "diagnostics", label: "Diagnostics" },
  { id: "about", label: "About" },
];

export function SettingsShell(props: {
  settings: UiSettings;
  diagnostics: Loadable<UiDiagnostics>;
  onReloadDiagnostics: () => void;
  onSettingsChanged: (updated: UiSettings) => void;
}) {
  const { settings, diagnostics, onReloadDiagnostics, onSettingsChanged } = props;
  const [selected, setSelected] = useState<SectionId>("general");

  return (
    <div className="shell">
      <nav className="sidebar" aria-label="Settings sections">
        <div className="brand">Nyvox</div>
        <ul>
          {NAV.map((item) => (
            <li key={item.id}>
              <button
                className={selected === item.id ? "nav-item active" : "nav-item"}
                aria-current={selected === item.id ? "page" : undefined}
                onClick={() => setSelected(item.id)}
              >
                {item.label}
              </button>
            </li>
          ))}
        </ul>
      </nav>

      <main className="content">
        {selected === "general" && (
          <GeneralSection
            settings={settings}
            diagnostics={diagnostics}
            onSettingsChanged={onSettingsChanged}
          />
        )}
        {selected === "recognition" && (
          <RecognitionSection
            settings={settings}
            diagnostics={diagnostics}
            onSaved={(updated) => {
              onSettingsChanged(updated);
              onReloadDiagnostics();
            }}
          />
        )}
        {selected === "input" && (
          <InputSection
            settings={settings}
            onSettingsChange={(updated) => {
              onSettingsChanged(updated);
              onReloadDiagnostics();
            }}
          />
        )}
        {selected === "output" && <OutputSection settings={settings} />}
        {selected === "privacy" && (
          <PrivacySection settings={settings} diagnostics={diagnostics} />
        )}
        {selected === "diagnostics" && (
          <DiagnosticsSection diagnostics={diagnostics} onReload={onReloadDiagnostics} />
        )}
        {selected === "about" && <AboutSection />}
      </main>
    </div>
  );
}
