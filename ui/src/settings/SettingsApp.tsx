import { useCallback, useEffect, useState } from "react";
import { getDiagnostics, getSettings } from "../lib/api";
import type { Loadable, UiDiagnostics, UiSettings } from "../lib/types";
import { I18nProvider, resolveLocale, translator } from "../i18n";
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

  const locale = resolveLocale(settings.status === "ready" ? settings.value.locale : "system");
  const t = translator(locale);

  if (settings.status === "loading") {
    return <div className="app-loading">{t("app.loading")}</div>;
  }

  if (settings.status === "error") {
    return (
      <div className="app-error">
        <p>{t("app.error.body")}</p>
        <pre>{settings.message}</pre>
        <button onClick={loadSettings}>{t("app.error.retry")}</button>
      </div>
    );
  }

  const onboardingDone = settings.value.onboarding_complete;

  return (
    <I18nProvider locale={locale}>
      {!onboardingDone ? (
        <OnboardingWizard
          settings={settings.value}
          diagnostics={diagnostics}
          onFinished={(updated) => setSettings({ status: "ready", value: updated })}
          onSettingsChanged={(updated) => setSettings({ status: "ready", value: updated })}
          onReloadDiagnostics={loadDiagnostics}
        />
      ) : (
        <SettingsShell
          settings={settings.value}
          diagnostics={diagnostics}
          onReloadDiagnostics={loadDiagnostics}
          onSettingsChanged={(updated) => setSettings({ status: "ready", value: updated })}
        />
      )}
    </I18nProvider>
  );
}
