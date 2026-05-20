import { useCallback, useEffect, useState } from "react";
import { getDiagnostics, getSettings } from "../lib/api";
import type { Loadable, UiDiagnostics, UiSettings } from "../lib/types";
import { SettingsShell } from "./SettingsShell";
import { OnboardingWizard } from "./OnboardingWizard";

export function SettingsApp() {
  const [settings, setSettings] = useState<Loadable<UiSettings>>({ status: "loading" });
  const [diagnostics, setDiagnostics] = useState<Loadable<UiDiagnostics>>({ status: "loading" });

  const loadSettings = useCallback(() => {
    setSettings({ status: "loading" });
    getSettings()
      .then((value) => setSettings({ status: "ready", value }))
      .catch((error) => setSettings({ status: "error", message: String(error) }));
  }, []);

  const loadDiagnostics = useCallback(() => {
    setDiagnostics({ status: "loading" });
    getDiagnostics()
      .then((value) => setDiagnostics({ status: "ready", value }))
      .catch((error) => setDiagnostics({ status: "error", message: String(error) }));
  }, []);

  useEffect(() => {
    loadSettings();
    loadDiagnostics();
  }, [loadSettings, loadDiagnostics]);

  if (settings.status === "loading") {
    return <div className="app-loading">載入設定中…</div>;
  }

  if (settings.status === "error") {
    return (
      <div className="app-error">
        <p>無法載入設定。</p>
        <pre>{settings.message}</pre>
        <button onClick={loadSettings}>重試</button>
      </div>
    );
  }

  const onboardingDone = settings.value.onboarding_complete;

  if (!onboardingDone) {
    return (
      <OnboardingWizard
        settings={settings.value}
        diagnostics={diagnostics}
        onFinished={(updated) => setSettings({ status: "ready", value: updated })}
        onSettingsChanged={(updated) => setSettings({ status: "ready", value: updated })}
        onReloadDiagnostics={loadDiagnostics}
      />
    );
  }

  return (
    <SettingsShell
      settings={settings.value}
      diagnostics={diagnostics}
      onReloadDiagnostics={loadDiagnostics}
      onSettingsChanged={(updated) => setSettings({ status: "ready", value: updated })}
    />
  );
}
