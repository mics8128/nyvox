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
import { boolBadge } from "./components";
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
    <div className="wizard">
      <div className="wizard-card">
        <header className="wizard-head">
          <div className="brand">Nyvox</div>
          <ol className="wizard-steps">
            {STEPS.map((s, i) => (
              <li
                key={s.id}
                className={i === stepIndex ? "active" : i < stepIndex ? "done" : ""}
              >
                <span className="step-num">{i + 1}</span>
                {t(s.labelKey)}
              </li>
            ))}
          </ol>
        </header>

        <div className="wizard-body">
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

        {error && <p className="wizard-error">{error}</p>}

        <footer className="wizard-foot">
          <button className="ghost" onClick={dismiss} disabled={busy}>
            {t("onboarding.setupLater")}
          </button>
          <div className="spacer" />
          {stepIndex > 0 && (
            <button className="ghost" onClick={back} disabled={busy}>
              {t("onboarding.back")}
            </button>
          )}
          {!isLast ? (
            <button className="primary" onClick={next} disabled={!canAdvance || busy}>
              {t("onboarding.next")}
            </button>
          ) : (
            <button className="primary" onClick={complete} disabled={busy}>
              {busy ? t("onboarding.finishing") : t("onboarding.finish")}
            </button>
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
    <div className="step">
      <h1>{t("onboarding.disclosure.title")}</h1>
      <p>
        {t("onboarding.disclosure.body", {
          host: props.host || t("onboarding.disclosure.notSet"),
          store: props.credentialStoreLabel,
        })}
      </p>
      <p className="muted">{t("onboarding.disclosure.titleNote")}</p>
      <label className="check">
        <input
          type="checkbox"
          checked={props.acknowledged}
          onChange={(e) => props.onToggle(e.currentTarget.checked)}
        />
        {t("onboarding.disclosure.consent")}
      </label>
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
    <div className="step">
      <h1>{t("onboarding.recognition.title")}</h1>
      <RecognitionForm settings={settings} credentialPresent={present} onSaved={onSaved} />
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
      <div className="step">
        <h1>{t("onboarding.permissions.title")}</h1>
        <p className="muted">{t("onboarding.permissions.loading")}</p>
      </div>
    );
  }

  const rows: { label: string; kind: PermissionKind; ready: boolean; why: string }[] = [
    {
      label: t("onboarding.permissions.mic.label"),
      kind: "microphone",
      ready: d.microphone_ready,
      why: t("onboarding.permissions.mic.why"),
    },
    {
      label: d.accessibility_label,
      kind: "accessibility",
      ready: d.accessibility_ready,
      why: t("onboarding.permissions.accessibility.why"),
    },
    {
      label: d.input_monitoring_label,
      kind: "input-monitoring",
      ready: d.input_monitoring_ready,
      why: t("onboarding.permissions.inputMonitoring.why"),
    },
  ];

  return (
    <div className="step">
      <h1>{t("onboarding.permissions.title")}</h1>
      <p>{t("onboarding.permissions.body")}</p>
      <div className="perm-list">
        {rows.map((r) => (
          <div className={`perm-row ${r.ready ? "is-ready" : "is-missing"}`} key={r.kind}>
            <div className="perm-main">
              <strong>{r.label}</strong> {boolBadge(r.ready)}
              <div className="hint">{r.why}</div>
            </div>
            {r.ready ? (
              <span className="perm-done">{t("onboarding.permissions.ready")}</span>
            ) : (
              <button className="primary" onClick={() => requestPermission(r.kind)}>
                {t("onboarding.permissions.openSettings")}
              </button>
            )}
          </div>
        ))}
      </div>

      {needsRelaunch && (
        <div className="perm-relaunch">
          <p>{t("onboarding.permissions.relaunch.body")}</p>
          <button className="primary" onClick={() => restartApp()}>
            {t("onboarding.permissions.relaunch.button")}
          </button>
        </div>
      )}

      {allReady && <p className="perm-ok">{t("onboarding.permissions.allReady")}</p>}
    </div>
  );
}

function HotkeyStep(props: {
  t: Translate;
  settings: UiSettings;
  onSettingsChanged: (updated: UiSettings) => void;
}) {
  return (
    <div className="step">
      <h1>{props.t("onboarding.hotkey.title")}</h1>
      <InputSection
        settings={props.settings}
        onSettingsChange={props.onSettingsChanged}
      />
    </div>
  );
}

function TestStep(props: { t: Translate; hotkey: string }) {
  return (
    <div className="step">
      <h1>{props.t("onboarding.test.title")}</h1>
      <p>{props.t("onboarding.test.body", { hotkey: props.hotkey })}</p>
    </div>
  );
}
