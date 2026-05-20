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
              retention={settings.raw_audio_retention}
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
  retention: string;
  credentialStoreLabel: string;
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
        <li>API key 儲存在 {props.credentialStoreLabel}，不會離開本機。</li>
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

function PermissionsStep(props: {
  diagnostics: Loadable<UiDiagnostics>;
  platform: string;
  onReloadDiagnostics: () => void;
}) {
  const { diagnostics, platform, onReloadDiagnostics } = props;
  const [needsRelaunch, setNeedsRelaunch] = useState(false);
  // Retain the last successful read so the list doesn't flash back to the
  // "loading" placeholder during each poll (the reloader briefly sets loading).
  const [lastGood, setLastGood] = useState<UiDiagnostics | null>(null);

  useEffect(() => {
    if (diagnostics.status === "ready") setLastGood(diagnostics.value);
  }, [diagnostics]);

  const d = lastGood;
  const hasData = d !== null;
  const allReady = d
    ? d.microphone_ready && d.accessibility_ready && d.input_monitoring_ready
    : false;

  // Re-poll while anything is missing. On macOS, also detect the "granted but
  // stale for this process" case, which only a relaunch fixes.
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
        <h1>權限</h1>
        <p className="muted">讀取權限狀態中…</p>
      </div>
    );
  }

  const rows: { label: string; kind: PermissionKind; ready: boolean; why: string }[] = [
    {
      label: "麥克風 Microphone",
      kind: "microphone",
      ready: d.microphone_ready,
      why: "錄音擷取語音。",
    },
    {
      label: d.accessibility_label,
      kind: "accessibility",
      ready: d.accessibility_ready,
      why: "把辨識文字插入使用中的應用程式。",
    },
    {
      label: d.input_monitoring_label,
      kind: "input-monitoring",
      ready: d.input_monitoring_ready,
      why: "偵測全域熱鍵。",
    },
  ];

  return (
    <div className="step">
      <h1>權限</h1>
      {platform === "macos" ? (
        <p>
          Nyvox 需要以下 macOS 權限。按「開啟設定」會自動把 Nyvox
          加入清單,你只要<strong>把開關打開</strong>即可——不需要拖拉檔案。
        </p>
      ) : (
        <p>
          Nyvox 需要麥克風、全域熱鍵與文字插入能力。按「開啟設定」會開啟對應的 Windows 設定頁。
        </p>
      )}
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

      {platform === "macos" && !d.accessibility_ready && (
        <ol className="perm-steps">
          <li>
            按「輔助功能」那列的<strong>開啟設定</strong>。
          </li>
          <li>
            在打開的「隱私權與安全性 ▸ 輔助功能」清單中,把 <strong>Nyvox</strong>{" "}
            旁邊的開關打開。
          </li>
          <li>
            若 macOS 跳出「Nyvox 必須重新啟動」,點<strong>結束並重新打開</strong>。
          </li>
        </ol>
      )}

      {needsRelaunch && (
        <div className="perm-relaunch">
          <p>輔助功能已授權,但需要重新啟動 Nyvox 才會生效。</p>
          <button className="primary" onClick={() => restartApp()}>
            重新啟動 Nyvox
          </button>
        </div>
      )}

      {allReady && <p className="perm-ok">全部權限已就緒 ✓</p>}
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
