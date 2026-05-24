import { useEffect, useState } from "react";
import {
  accessibilityNeedsRelaunch,
  markOnboardingComplete,
  markOnboardingDismissed,
  requestPermission,
  restartApp,
  type PermissionKind,
} from "../lib/api";
import type { Loadable, UiDiagnostics, UiSettings } from "../lib/types";
import { Button, cx } from "./components";
import { InputSection } from "./sections/InputSection";
import { RecognitionForm } from "./RecognitionForm";
import { useT, type Translate } from "../i18n";
import { errorMessageFrom } from "../lib/errors";

type StepId = "disclosure" | "recognition" | "permissions" | "hotkey" | "test";

const STEPS: { id: StepId; labelKey: MessageStepKey }[] = [
  { id: "disclosure", labelKey: "onboarding.step.disclosure" },
  { id: "recognition", labelKey: "onboarding.step.recognition" },
  { id: "permissions", labelKey: "onboarding.step.permissions" },
  { id: "hotkey", labelKey: "onboarding.step.hotkey" },
  { id: "test", labelKey: "onboarding.step.test" },
];

type MessageStepKey =
  | "onboarding.step.disclosure"
  | "onboarding.step.recognition"
  | "onboarding.step.permissions"
  | "onboarding.step.hotkey"
  | "onboarding.step.test";

export function OnboardingWizard(props: {
  settings: UiSettings;
  diagnostics: Loadable<UiDiagnostics>;
  onFinished: (updated: UiSettings) => void;
  onSettingsChanged: (updated: UiSettings) => void;
  onReloadDiagnostics: () => void;
}) {
  const { settings, diagnostics, onFinished, onSettingsChanged, onReloadDiagnostics } = props;
  const t = useT();
  const [stepIndex, setStepIndex] = useState(0);
  const [acknowledged, setAcknowledged] = useState(settings.remote_disclosure_acknowledged);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const step = STEPS[stepIndex];
  const isLast = stepIndex === STEPS.length - 1;
  const canAdvance = step.id === "disclosure" ? acknowledged : true;

  function next() {
    if (stepIndex < STEPS.length - 1) setStepIndex(stepIndex + 1);
  }
  function back() {
    if (stepIndex > 0) setStepIndex(stepIndex - 1);
  }

  async function complete() {
    setBusy(true);
    setError(null);
    try {
      const updated = await markOnboardingComplete();
      onFinished(updated);
    } catch (e) {
      setError(errorMessageFrom(e, t));
      setBusy(false);
    }
  }

  async function dismiss() {
    setBusy(true);
    setError(null);
    try {
      const updated = await markOnboardingDismissed();
      onFinished(updated);
    } catch (e) {
      setError(errorMessageFrom(e, t));
      setBusy(false);
    }
  }

  return (
    <div className="wizard min-h-screen flex items-center justify-center p-6 bg-gradient-to-br from-surface to-surface-elevated/40">
      <div className="wizard-card w-full max-w-2xl rounded-2xl glass-panel p-6 flex flex-col gap-6 shadow-pop transition-all duration-300">
        <header className="wizard-head flex flex-col gap-4 border-b border-border/30 pb-4">
          <div className="flex items-center justify-between">
            <div className="brand text-xl font-bold tracking-wide bg-gradient-to-r from-accent to-accent-contrast bg-clip-text text-transparent">Nyvox</div>
            <div className="text-xs text-text-faint font-semibold uppercase tracking-wider">
              {t("onboarding.step.progress", { current: stepIndex + 1, total: STEPS.length })}
            </div>
          </div>

          <ol className="wizard-steps flex items-center justify-between gap-1 mt-2 list-none p-0 m-0 w-full relative">
            {STEPS.map((s, i) => {
              const isActive = i === stepIndex;
              const isDone = i < stepIndex;
              return (
                <li
                  key={s.id}
                  className={cx(
                    "flex items-center gap-1.5 px-3 py-1 rounded-full text-xs font-semibold transition-all duration-200 select-none",
                    isActive
                      ? "bg-accent/15 text-accent border border-accent/30 ring-4 ring-accent/10"
                      : isDone
                        ? "text-ok bg-ok-soft/10 border border-ok/20"
                        : "text-text-faint border border-transparent"
                  )}
                >
                  <span className={cx(
                    "flex items-center justify-center w-4 h-4 rounded-full text-[10px] font-bold",
                    isActive
                      ? "bg-accent text-accent-contrast"
                      : isDone
                        ? "bg-ok text-accent-contrast"
                        : "bg-surface-input text-text-faint"
                  )}>
                    {isDone ? "✓" : i + 1}
                  </span>
                  <span className="max-[480px]:hidden">{t(s.labelKey)}</span>
                </li>
              );
            })}
          </ol>
        </header>

        <div className="wizard-body min-h-[280px]">
          {step.id === "disclosure" && (
            <DisclosureStep
              t={t}
              host={settings.endpoint_host}
              credentialStoreLabel={settings.credential_store_label}
              acknowledged={acknowledged}
              onToggle={setAcknowledged}
            />
          )}
          {step.id === "recognition" && (
            <RecognitionStep
              t={t}
              settings={settings}
              diagnostics={diagnostics}
              onSaved={(updated) => {
                onSettingsChanged(updated);
                onReloadDiagnostics();
              }}
            />
          )}
          {step.id === "permissions" && (
            <PermissionsStep
              t={t}
              diagnostics={diagnostics}
              onReloadDiagnostics={onReloadDiagnostics}
            />
          )}
          {step.id === "hotkey" && (
            <HotkeyStep t={t} settings={settings} onSettingsChanged={onSettingsChanged} />
          )}
          {step.id === "test" && <TestStep t={t} hotkey={settings.hotkey_binding_label || settings.hotkey} />}
        </div>

        {error && <p className="wizard-error text-sm text-bad bg-bad-soft/20 border border-bad/20 p-2.5 rounded-lg m-0">{error}</p>}

        <footer className="wizard-foot flex items-center gap-3 border-t border-border/30 pt-4">
          <Button variant="ghost" onClick={dismiss} disabled={busy}>
            {t("onboarding.setupLater")}
          </Button>
          <div className="flex-1" />
          {stepIndex > 0 && (
            <Button variant="ghost" onClick={back} disabled={busy}>
              {t("onboarding.back")}
            </Button>
          )}
          {!isLast ? (
            <Button onClick={next} disabled={!canAdvance || busy}>
              {t("onboarding.next")}
            </Button>
          ) : (
            <Button onClick={complete} disabled={busy}>
              {busy ? t("onboarding.finishing") : t("onboarding.finish")}
            </Button>
          )}
        </footer>
      </div>
    </div>
  );
}

function DisclosureStep(props: {
  t: Translate;
  host: string;
  credentialStoreLabel: string;
  acknowledged: boolean;
  onToggle: (v: boolean) => void;
}) {
  const { t } = props;
  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-bold tracking-tight text-text m-0">{t("onboarding.disclosure.title")}</h1>
        <p className="text-sm text-text-muted m-0">
          {t("onboarding.disclosure.body", {
            host: props.host || t("onboarding.disclosure.notSet"),
            store: props.credentialStoreLabel,
          })}
        </p>
      </div>

      <div className="grid grid-cols-2 gap-4 max-[480px]:grid-cols-1">
        <div className="flex flex-col gap-2 p-4 rounded-xl border border-border bg-surface-elevated/40">
          <div className="flex items-center gap-2">
            <span className="flex items-center justify-center w-6 h-6 rounded-full bg-ok-soft text-ok text-xs">🔒</span>
            <h2 className="text-sm font-semibold text-text m-0">{t("onboarding.disclosure.local.title")}</h2>
          </div>
          <p className="text-xs text-text-muted m-0 leading-relaxed">{t("onboarding.disclosure.local.body")}</p>
        </div>

        <div className="flex flex-col gap-2 p-4 rounded-xl border border-border bg-surface-elevated/40">
          <div className="flex items-center gap-2">
            <span className="flex items-center justify-center w-6 h-6 rounded-full bg-accent-soft text-accent text-xs">☁️</span>
            <h2 className="text-sm font-semibold text-text m-0">{t("onboarding.disclosure.cloud.title")}</h2>
          </div>
          <p className="text-xs text-text-muted m-0 leading-relaxed">{t("onboarding.disclosure.cloud.body")}</p>
        </div>
      </div>

      <div className="flex flex-col gap-2 border-t border-border/30 pt-4">
        <p className="text-xs text-text-faint m-0">{t("onboarding.disclosure.titleNote")}</p>
        <label className="flex items-center gap-2.5 cursor-pointer text-sm text-text select-none mt-2">
          <input
            type="checkbox"
            checked={props.acknowledged}
            className="w-4 h-4 rounded border-border-strong bg-surface-input text-accent focus:ring-accent accent-accent transition-all cursor-pointer"
            onChange={(e) => props.onToggle(e.currentTarget.checked)}
          />
          <span className="font-medium">{t("onboarding.disclosure.consent")}</span>
        </label>
      </div>
    </div>
  );
}

function RecognitionStep(props: {
  t: Translate;
  settings: UiSettings;
  diagnostics: Loadable<UiDiagnostics>;
  onSaved: (updated: UiSettings) => void;
}) {
  const { t, settings, diagnostics, onSaved } = props;
  const present = diagnostics.status === "ready" ? diagnostics.value.credential_present : false;
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-bold tracking-tight text-text m-0">{t("onboarding.recognition.title")}</h1>
        <p className="text-sm text-text-muted m-0">{t("recognition.section.desc")}</p>
      </div>
      <div className="border border-border/30 bg-surface-elevated/20 rounded-xl p-4 mt-2">
        <RecognitionForm settings={settings} credentialPresent={present} onSaved={onSaved} />
      </div>
    </div>
  );
}

function PermissionsStep(props: {
  t: Translate;
  diagnostics: Loadable<UiDiagnostics>;
  onReloadDiagnostics: () => void;
}) {
  const { t, diagnostics, onReloadDiagnostics } = props;
  const [needsRelaunch, setNeedsRelaunch] = useState(false);
  const [lastGood, setLastGood] = useState<UiDiagnostics | null>(null);

  useEffect(() => {
    if (diagnostics.status === "ready") setLastGood(diagnostics.value);
  }, [diagnostics]);

  const d = lastGood;
  const hasData = d !== null;
  const allReady = d
    ? d.microphone_ready && d.accessibility_ready && d.input_monitoring_ready
    : false;

  useEffect(() => {
    if (!hasData || allReady) return;
    const id = setInterval(() => {
      onReloadDiagnostics();
      accessibilityNeedsRelaunch()
        .then(setNeedsRelaunch)
        .catch(() => {});
    }, 1200);
    return () => clearInterval(id);
  }, [hasData, allReady, onReloadDiagnostics]);

  if (!d) {
    return (
      <div className="flex flex-col items-center justify-center py-12 gap-3">
        <h1 className="text-xl font-bold text-text m-0">{t("onboarding.permissions.title")}</h1>
        <p className="text-sm text-text-faint m-0">{t("onboarding.permissions.loading")}</p>
      </div>
    );
  }

  const rows: { label: string; kind: PermissionKind; ready: boolean; why: string; icon: string }[] = [
    {
      label: t("onboarding.permissions.mic.label"),
      kind: "microphone",
      ready: d.microphone_ready,
      why: t("onboarding.permissions.mic.why"),
      icon: "🎙️",
    },
    {
      label: d.accessibility_label,
      kind: "accessibility",
      ready: d.accessibility_ready,
      why: t("onboarding.permissions.accessibility.why"),
      icon: "⌨️",
    },
    {
      label: d.input_monitoring_label,
      kind: "input-monitoring",
      ready: d.input_monitoring_ready,
      why: t("onboarding.permissions.inputMonitoring.why"),
      icon: "🎯",
    },
  ];

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-bold tracking-tight text-text m-0">{t("onboarding.permissions.title")}</h1>
        <p className="text-sm text-text-muted m-0">{t("onboarding.permissions.body")}</p>
      </div>

      <div className="grid grid-cols-3 gap-4 max-[560px]:grid-cols-1">
        {rows.map((r) => (
          <div
            key={r.kind}
            className={cx(
              "flex flex-col justify-between items-start gap-4 p-4 rounded-xl border transition-all duration-200 bg-surface-elevated/40",
              r.ready ? "border-ok/30 hover:border-ok/60" : "border-warn/30 hover:border-warn/60"
            )}
          >
            <div className="flex flex-col gap-2 w-full">
              <div className="flex items-center justify-between w-full">
                <span className="text-2xl">{r.icon}</span>
                <span className={cx(
                  "text-[10px] font-bold uppercase tracking-wider px-2 py-0.5 rounded-full border shadow-xs",
                  r.ready
                    ? "bg-ok-soft text-ok border-ok/20"
                    : "bg-warn-soft text-warn border-warn/20"
                )}>
                  {r.ready ? t("onboarding.permissions.ready") : t("badge.blocked")}
                </span>
              </div>
              <div className="mt-1">
                <h3 className="text-sm font-semibold text-text m-0">{r.label}</h3>
                <p className="text-xs text-text-muted mt-1 m-0 leading-relaxed">{r.why}</p>
              </div>
            </div>

            <div className="w-full pt-2">
              {r.ready ? (
                <div className="flex items-center justify-center w-full py-1.5 text-xs font-semibold text-ok bg-ok-soft/30 rounded-lg border border-ok/10">
                  ✓ {t("onboarding.permissions.ready")}
                </div>
              ) : (
                <Button
                  className="w-full text-xs py-1.5"
                  onClick={() => requestPermission(r.kind)}
                >
                  {t("onboarding.permissions.openSettings")}
                </Button>
              )}
            </div>
          </div>
        ))}
      </div>

      {needsRelaunch && (
        <div className="flex flex-col sm:flex-row items-center justify-between gap-4 p-4 border border-accent/30 rounded-xl bg-accent-soft/30 animate-pulse-slow">
          <div className="flex flex-col gap-1">
            <h4 className="text-sm font-semibold text-text m-0">Relaunch Required</h4>
            <p className="text-xs text-text-muted m-0">{t("onboarding.permissions.relaunch.body")}</p>
          </div>
          <Button onClick={() => restartApp()} className="shrink-0 text-xs py-1.5">
            {t("onboarding.permissions.relaunch.button")}
          </Button>
        </div>
      )}

      {allReady && (
        <div className="flex items-center gap-2 py-2 px-3 bg-ok-soft/20 border border-ok/20 rounded-lg text-ok font-semibold text-sm w-fit self-center">
          <span>✓</span>
          <span>{t("onboarding.permissions.allReady")}</span>
        </div>
      )}
    </div>
  );
}

function HotkeyStep(props: {
  t: Translate;
  settings: UiSettings;
  onSettingsChanged: (updated: UiSettings) => void;
}) {
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-bold tracking-tight text-text m-0">{props.t("onboarding.hotkey.title")}</h1>
        <p className="text-sm text-text-muted m-0">{props.t("input.section.desc")}</p>
      </div>
      <div className="border border-border/30 bg-surface-elevated/20 rounded-xl p-5 mt-2">
        <InputSection
          settings={props.settings}
          onSettingsChange={props.onSettingsChanged}
        />
      </div>
    </div>
  );
}

function TestStep(props: { t: Translate; hotkey: string }) {
  return (
    <div className="flex flex-col gap-5 py-2">
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-bold tracking-tight text-text m-0">{props.t("onboarding.test.title")}</h1>
        <p className="text-sm text-text-muted m-0 leading-relaxed">
          {props.t("onboarding.test.body", { hotkey: props.hotkey })}
        </p>
      </div>
      <div className="flex flex-col items-center justify-center p-8 rounded-xl border border-dashed border-border-strong bg-surface-elevated/20 mt-2">
        <div className="flex items-center justify-center w-16 h-16 rounded-full bg-accent-soft/30 text-accent text-3xl animate-bounce mb-4">
          🎙️
        </div>
        <p className="text-sm text-text font-medium text-center m-0">Try it out in any app!</p>
        <p className="text-xs text-text-faint text-center mt-1.5 m-0 max-w-[320px]">
          Press your hotkey, speak, and see your words inserted instantly right at your cursor.
        </p>
      </div>
    </div>
  );
}
