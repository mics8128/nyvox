import { useState } from "react";
import { markOnboardingComplete, markOnboardingDismissed } from "../lib/api";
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
              retention={settings.raw_audio_retention}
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
          {step.id === "permissions" && <PermissionsStep diagnostics={diagnostics} />}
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
  retention: string;
  acknowledged: boolean;
  onToggle: (v: boolean) => void;
}) {
  return (
    <div className="step">
      <h1>遠端辨識揭露</h1>
      <p>
        Nyvox MVP 使用雲端辨識：你的語音音訊會送往設定的 OpenAI-compatible endpoint
        <strong> {props.host || "（尚未設定）"}</strong> 進行轉寫。
      </p>
      <ul className="bullets">
        <li>API key 儲存在 macOS Keychain，不會離開本機。</li>
        <li>預設不保存原始音訊（raw-audio retention：{props.retention}）。</li>
        <li>診斷資料不含原始音訊、API key 或目標應用內文。</li>
      </ul>
      <label className="check">
        <input
          type="checkbox"
          checked={props.acknowledged}
          onChange={(e) => props.onToggle(e.currentTarget.checked)}
        />
        我了解音訊會送往上述雲端 endpoint。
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
      <h1>辨識設定</h1>
      <p>設定 OpenAI-compatible endpoint、模型與 API key：</p>
      <RecognitionForm settings={settings} credentialPresent={present} onSaved={onSaved} />
    </div>
  );
}

function PermissionsStep(props: { diagnostics: Loadable<UiDiagnostics> }) {
  const { diagnostics } = props;
  if (diagnostics.status !== "ready") {
    return (
      <div className="step">
        <h1>權限</h1>
        <p className="muted">讀取權限狀態中…</p>
      </div>
    );
  }
  const d = diagnostics.value;
  const rows: { label: string; ready: boolean; why: string; pane: string }[] = [
    {
      label: "Microphone",
      ready: d.microphone_ready,
      why: "錄音擷取語音。",
      pane: "Privacy & Security ▸ Microphone",
    },
    {
      label: "Accessibility",
      ready: d.accessibility_ready,
      why: "把文字插入使用中的應用程式。",
      pane: "Privacy & Security ▸ Accessibility",
    },
    {
      label: "Input Monitoring",
      ready: d.input_monitoring_ready,
      why: "偵測全域熱鍵。",
      pane: "Privacy & Security ▸ Input Monitoring",
    },
  ];
  return (
    <div className="step">
      <h1>權限</h1>
      <p>缺少的權限請在 macOS「系統設定」對應面板開啟：</p>
      <div className="perm-list">
        {rows.map((r) => (
          <div className="perm-row" key={r.label}>
            <div className="perm-main">
              <strong>{r.label}</strong> {boolBadge(r.ready)}
              <div className="hint">{r.why}</div>
            </div>
            <code className="perm-pane">{r.pane}</code>
          </div>
        ))}
      </div>
    </div>
  );
}

function HotkeyStep(props: { settings: UiSettings }) {
  return (
    <div className="step">
      <h1>熱鍵</h1>
      <p>使用以下熱鍵啟動語音輸入（自訂於後續版本提供）：</p>
      <dl className="kv">
        <dt>Hotkey</dt>
        <dd>
          <code>{props.settings.hotkey}</code>
        </dd>
        <dt>Activation</dt>
        <dd>{props.settings.activation_mode}</dd>
      </dl>
    </div>
  );
}

function TestStep(props: { hotkey: string }) {
  return (
    <div className="step">
      <h1>試錄一次</h1>
      <p>
        把游標放到任一輸入欄位，按下 <code>{props.hotkey}</code> 開始講話。
        語音輸入啟動時，HUD 會浮現於螢幕下方；完成後文字會落到游標位置。
      </p>
      <p className="muted">
        準備好就按「完成設定」。日後可從 General 分頁查看狀態、從 Diagnostics 檢視最近一次 session。
      </p>
    </div>
  );
}
