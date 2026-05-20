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
import { RecognitionForm } from "./RecognitionForm";

type StepId = "disclosure" | "recognition" | "permissions" | "hotkey" | "test";

const STEPS: { id: StepId; label: string }[] = [
  { id: "disclosure", label: "Disclosure" },
  { id: "recognition", label: "Recognition" },
  { id: "permissions", label: "Permissions" },
  { id: "hotkey", label: "Hotkey" },
  { id: "test", label: "Test dictation" },
];

export function OnboardingWizard(props: {
  settings: UiSettings;
  diagnostics: Loadable<UiDiagnostics>;
  onFinished: (updated: UiSettings) => void;
  onSettingsChanged: (updated: UiSettings) => void;
  onReloadDiagnostics: () => void;
}) {
  const { settings, diagnostics, onFinished, onSettingsChanged, onReloadDiagnostics } = props;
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
      setError(String(e));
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
      setError(String(e));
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
                {s.label}
              </li>
            ))}
          </ol>
        </header>

        <div className="wizard-body">
          {step.id === "disclosure" && (
            <DisclosureStep
              host={settings.endpoint_host}
              credentialStoreLabel={settings.credential_store_label}
              acknowledged={acknowledged}
              onToggle={setAcknowledged}
            />
          )}
          {step.id === "recognition" && (
            <RecognitionStep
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
              diagnostics={diagnostics}
              platform={settings.platform}
              onReloadDiagnostics={onReloadDiagnostics}
            />
          )}
          {step.id === "hotkey" && <HotkeyStep settings={settings} />}
          {step.id === "test" && <TestStep hotkey={settings.hotkey} />}
        </div>

        {error && <p className="wizard-error">{error}</p>}

        <footer className="wizard-foot">
          <button className="ghost" onClick={dismiss} disabled={busy}>
            Set up later
          </button>
          <div className="spacer" />
          {stepIndex > 0 && (
            <button className="ghost" onClick={back} disabled={busy}>
              上一步
            </button>
          )}
          {!isLast ? (
            <button className="primary" onClick={next} disabled={!canAdvance || busy}>
              下一步
            </button>
          ) : (
            <button className="primary" onClick={complete} disabled={busy}>
              {busy ? "完成中…" : "完成設定"}
            </button>
          )}
        </footer>
      </div>
    </div>
  );
}

function DisclosureStep(props: {
  host: string;
  credentialStoreLabel: string;
  acknowledged: boolean;
  onToggle: (v: boolean) => void;
}) {
  return (
    <div className="step">
      <h1>隱私與資料流向</h1>
      <p>
        Nyvox 會將音訊傳送至 <strong>{props.host || "（尚未設定）"}</strong> 進行辨識。
        API key 安全儲存於 {props.credentialStoreLabel}，音訊在辨識完成後即丟棄，且診斷資訊不會包含任何敏感內容。
      </p>
      <label className="check">
        <input
          type="checkbox"
          checked={props.acknowledged}
          onChange={(e) => props.onToggle(e.currentTarget.checked)}
        />
        我同意將語音傳送至上述伺服器進行辨識。
      </label>
    </div>
  );
}

function RecognitionStep(props: {
  settings: UiSettings;
  diagnostics: Loadable<UiDiagnostics>;
  onSaved: (updated: UiSettings) => void;
}) {
  const { settings, diagnostics, onSaved } = props;
  const present = diagnostics.status === "ready" ? diagnostics.value.credential_present : false;
  return (
    <div className="step">
      <h1>語音辨識設定</h1>
      <RecognitionForm settings={settings} credentialPresent={present} onSaved={onSaved} />
    </div>
  );
}

function PermissionsStep(props: {
  diagnostics: Loadable<UiDiagnostics>;
  platform: string;
  onReloadDiagnostics: () => void;
}) {
  const { diagnostics, platform, onReloadDiagnostics } = props;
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
      if (platform === "macos") {
        accessibilityNeedsRelaunch()
          .then(setNeedsRelaunch)
          .catch(() => {});
      }
    }, 1200);
    return () => clearInterval(id);
  }, [hasData, allReady, platform, onReloadDiagnostics]);

  if (!d) {
    return (
      <div className="step">
        <h1>授權必要權限</h1>
        <p className="muted">正在讀取權限狀態…</p>
      </div>
    );
  }

  const rows: { label: string; kind: PermissionKind; ready: boolean; why: string }[] = [
    {
      label: "麥克風 (Microphone)",
      kind: "microphone",
      ready: d.microphone_ready,
      why: "用於錄製您的語音音訊。",
    },
    {
      label: d.accessibility_label,
      kind: "accessibility",
      ready: d.accessibility_ready,
      why: "用於將辨識後的文字輸入至目前的應用程式。",
    },
    {
      label: d.input_monitoring_label,
      kind: "input-monitoring",
      ready: d.input_monitoring_ready,
      why: "用於偵測全域快捷鍵以啟動錄音。",
    },
  ];

  return (
    <div className="step">
      <h1>授權必要權限</h1>
      <p>
        請啟用以下權限。點擊「開啟設定」後，在系統設定中允許 <strong>Nyvox</strong> 即可。
      </p>
      <div className="perm-list">
        {rows.map((r) => (
          <div className={`perm-row ${r.ready ? "is-ready" : "is-missing"}`} key={r.kind}>
            <div className="perm-main">
              <strong>{r.label}</strong> {boolBadge(r.ready)}
              <div className="hint">{r.why}</div>
            </div>
            {r.ready ? (
              <span className="perm-done">已就緒</span>
            ) : (
              <button className="primary" onClick={() => requestPermission(r.kind)}>
                開啟設定
              </button>
            )}
          </div>
        ))}
      </div>

      {needsRelaunch && (
        <div className="perm-relaunch">
          <p>輔助功能已授權，需重啟 Nyvox 以使設定生效。</p>
          <button className="primary" onClick={() => restartApp()}>
            重啟 Nyvox
          </button>
        </div>
      )}

      {allReady && <p className="perm-ok">所有權限已啟用 ✓</p>}
    </div>
  );
}

function HotkeyStep(props: { settings: UiSettings }) {
  return (
    <div className="step">
      <h1>啟動快捷鍵</h1>
      <p>請使用預設快捷鍵啟動語音輸入：</p>
      <dl className="kv">
        <dt>快捷鍵</dt>
        <dd>
          <code>{props.settings.hotkey}</code>
        </dd>
        <dt>啟用模式</dt>
        <dd>{props.settings.activation_mode}</dd>
      </dl>
    </div>
  );
}

function TestStep(props: { hotkey: string }) {
  return (
    <div className="step">
      <h1>測試語音輸入</h1>
      <p>
        將游標置於任意輸入欄，按下 <code>{props.hotkey}</code> 並開始說話。
        辨識完成後文字將自動輸入。
      </p>
    </div>
  );
}
