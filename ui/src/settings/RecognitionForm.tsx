import { useState } from "react";
import { saveApiKey, saveRecognitionSettings, testRecognitionConnection } from "../lib/api";
import type { ConnectionTestResult, UiSettings } from "../lib/types";

// Editable OpenAI-compatible recognition setup. Used in both the onboarding
// wizard and the Recognition settings section. The API key is written to the
// platform credential store by the backend; it is never prefilled or read back
// into JS.
export function RecognitionForm(props: {
  settings: UiSettings;
  credentialPresent: boolean;
  onSaved: (updated: UiSettings) => void;
}) {
  const { settings, credentialPresent, onSaved } = props;
  const [endpoint, setEndpoint] = useState(settings.endpoint_base_url);
  const [model, setModel] = useState(settings.model);
  const [apiKey, setApiKey] = useState("");
  const [dirty, setDirty] = useState(false);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<{ kind: "ok" | "error"; text: string } | null>(null);
  const [testing, setTesting] = useState(false);
  const [testResult, setTestResult] = useState<ConnectionTestResult | null>(null);

  async function save() {
    setBusy(true);
    setMessage(null);
    try {
      const updated = await saveRecognitionSettings(endpoint, model);
      if (apiKey.trim() !== "") {
        await saveApiKey(apiKey);
        setApiKey("");
      }
      onSaved(updated);
      setDirty(false);
      setMessage({ kind: "ok", text: "已儲存" });
    } catch (e) {
      setMessage({ kind: "error", text: String(e) });
    } finally {
      setBusy(false);
    }
  }

  async function test() {
    setTesting(true);
    setTestResult(null);
    try {
      setTestResult(await testRecognitionConnection());
    } catch (e) {
      setTestResult({
        ok: false,
        classification: null,
        error_code: null,
        message: String(e),
        warnings: [],
      });
    } finally {
      setTesting(false);
    }
  }

  return (
    <div className="rec-form">
      <label className="form-row">
        <span>Endpoint base URL</span>
        <input
          type="url"
          value={endpoint}
          placeholder="https://api.openai.com/v1"
          onChange={(e) => {
            setEndpoint(e.currentTarget.value);
            setDirty(true);
          }}
          spellCheck={false}
          autoCapitalize="off"
        />
      </label>

      <label className="form-row">
        <span>Model</span>
        <input
          type="text"
          value={model}
          placeholder="gpt-4o-mini-transcribe"
          onChange={(e) => {
            setModel(e.currentTarget.value);
            setDirty(true);
          }}
          spellCheck={false}
          autoCapitalize="off"
        />
      </label>

      <label className="form-row">
        <span>API key</span>
        <input
          type="password"
          value={apiKey}
          placeholder={credentialPresent ? "已儲存（輸入以取代）" : "sk-…"}
          onChange={(e) => {
            setApiKey(e.currentTarget.value);
            setDirty(true);
          }}
          spellCheck={false}
          autoCapitalize="off"
          autoComplete="off"
        />
      </label>
      <p className="form-hint">
        API key 會存進 {settings.credential_store_label}，不會離開本機，也不會顯示回畫面。
      </p>

      <div className="form-actions">
        <button className="primary" onClick={save} disabled={busy}>
          {busy ? "儲存中…" : "儲存"}
        </button>
        <button onClick={test} disabled={busy || testing}>
          {testing ? "測試中…" : "測試連線"}
        </button>
        {message && (
          <span className={message.kind === "ok" ? "form-msg ok" : "form-msg error"}>
            {message.text}
          </span>
        )}
      </div>

      <p className="form-hint">
        測試連線會用<strong>已儲存</strong>的設定，對你的 endpoint 發送一個極小的測試請求。
        {dirty ? "（目前有未儲存的變更，請先按儲存。）" : ""}
      </p>

      {testResult && (
        <div className={testResult.ok ? "test-result ok" : "test-result error"}>
          <div className="test-line">
            {testResult.ok ? "✓ " : "✕ "}
            {testResult.message}
            {testResult.ok && testResult.classification ? (
              <code className="test-cap">{testResult.classification}</code>
            ) : null}
            {!testResult.ok && testResult.error_code ? (
              <code className="test-code">{testResult.error_code}</code>
            ) : null}
          </div>
          {testResult.warnings.length > 0 && (
            <ul className="test-warnings">
              {testResult.warnings.map((w, i) => (
                <li key={i}>{w}</li>
              ))}
            </ul>
          )}
        </div>
      )}
    </div>
  );
}
