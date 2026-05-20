import { useState } from "react";
import {
  saveApiKey,
  saveRecognitionPrompt,
  saveRecognitionSettings,
  scanEndpointCapability,
} from "../lib/api";
import type { ConnectionTestResult, UiSettings } from "../lib/types";

// Default language guidance shown as the Prompts placeholder. It is only a hint;
// an empty field sends no prompt (and therefore no language hint) to the provider.
const PROMPT_PLACEHOLDER = "繁體中文，可中英混合；可加入專有名詞、語氣或格式指引…";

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
  const [prompt, setPrompt] = useState(settings.prompt);
  const [dirty, setDirty] = useState(false);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<{ kind: "ok" | "error"; text: string } | null>(null);
  const [scanning, setScanning] = useState(false);
  const [scanResult, setScanResult] = useState<ConnectionTestResult | null>(null);

  async function save() {
    setBusy(true);
    setMessage(null);
    try {
      await saveRecognitionSettings(endpoint, model);
      if (apiKey.trim() !== "") {
        await saveApiKey(apiKey);
        setApiKey("");
      }
      const updated = await saveRecognitionPrompt(prompt);
      onSaved(updated);
      setDirty(false);
      setMessage({ kind: "ok", text: "已儲存" });
    } catch (e) {
      setMessage({ kind: "error", text: String(e) });
    } finally {
      setBusy(false);
    }
  }

  async function scan() {
    setScanning(true);
    setScanResult(null);
    try {
      setScanResult(await scanEndpointCapability());
    } catch (e) {
      setScanResult({
        ok: false,
        classification: null,
        error_code: null,
        message: String(e),
        warnings: [],
      });
    } finally {
      setScanning(false);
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

      <label className="form-row">
        <span>Prompts</span>
        <textarea
          className="form-prompt"
          value={prompt}
          placeholder={PROMPT_PLACEHOLDER}
          rows={2}
          onChange={(e) => {
            setPrompt(e.currentTarget.value);
            setDirty(true);
          }}
          spellCheck={false}
        />
      </label>
      <p className="form-hint">
        給辨識模型的額外指引（語言、專有名詞、語氣）。留空則不送出 prompt。
      </p>

      <p className="form-hint">
        API key 會存進 {settings.credential_store_label}，不會離開本機，也不會顯示回畫面。
      </p>

      <div className="form-actions">
        <button className="primary" onClick={save} disabled={busy}>
          {busy ? "儲存中…" : "儲存"}
        </button>
        <button onClick={scan} disabled={busy || scanning}>
          {scanning ? "掃描中…" : "掃描端點能力"}
        </button>
        {message && (
          <span className={message.kind === "ok" ? "form-msg ok" : "form-msg error"}>
            {message.text}
          </span>
        )}
      </div>

      <p className="form-hint">
        掃描會用<strong>已儲存</strong>的設定，偵測此端點支援的辨識方式（batch / batch+sse /
        realtime）並記住；之後聽寫就照偵測到的能力走，不再每次重測。
        {dirty ? "（目前有未儲存的變更，請先按儲存。）" : ""}
      </p>

      {scanResult && (
        <div className={scanResult.ok ? "test-result ok" : "test-result error"}>
          <div className="test-line">
            {scanResult.ok ? "✓ " : "✕ "}
            {scanResult.message}
            {scanResult.ok && scanResult.classification ? (
              <code className="test-cap">{scanResult.classification}</code>
            ) : null}
            {!scanResult.ok && scanResult.error_code ? (
              <code className="test-code">{scanResult.error_code}</code>
            ) : null}
          </div>
          {scanResult.warnings.length > 0 && (
            <ul className="test-warnings">
              {scanResult.warnings.map((w, i) => (
                <li key={i}>{w}</li>
              ))}
            </ul>
          )}
        </div>
      )}
    </div>
  );
}
