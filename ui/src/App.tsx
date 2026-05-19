import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./App.css";

type UiSettings = {
  activation_mode: string;
  hotkey: string;
  endpoint_base_url: string;
  endpoint_host: string;
  model: string;
  language_profile: string;
  partial_transcripts: boolean;
  output_mode: string;
  onboarding_complete: boolean;
  remote_disclosure_acknowledged: boolean;
  raw_audio_retention: string;
};

type UiDiagnostics = {
  microphone_ready: boolean;
  accessibility_ready: boolean;
  input_monitoring_ready: boolean;
  endpoint_host: string;
  credential_present: boolean;
  credential_source: string;
  provider_capability: string;
  selected_upload_encoder: string;
  network_reachable: boolean;
  last_session_status: string;
  privacy_safe: boolean;
};

type UiSessionEvent = {
  sequence: number;
  kind: string;
  text?: string | null;
  dropped_audio_level_events: number;
};

const fallbackSettings: UiSettings = {
  activation_mode: "push-to-talk",
  hotkey: "RightOption",
  endpoint_base_url: "https://api.openai.com",
  endpoint_host: "api.openai.com",
  model: "gpt-4o-mini-transcribe",
  language_profile: "Traditional Chinese + English",
  partial_transcripts: true,
  output_mode: "auto-insert",
  onboarding_complete: false,
  remote_disclosure_acknowledged: false,
  raw_audio_retention: "off",
};

const fallbackDiagnostics: UiDiagnostics = {
  microphone_ready: true,
  accessibility_ready: true,
  input_monitoring_ready: true,
  endpoint_host: "api.openai.com",
  credential_present: false,
  credential_source: "missing",
  provider_capability: "batch+sse",
  selected_upload_encoder: "wav-pcm16",
  network_reachable: true,
  last_session_status: "none",
  privacy_safe: true,
};

function App() {
  const [settings, setSettings] = useState<UiSettings>(fallbackSettings);
  const [diagnostics, setDiagnostics] = useState<UiDiagnostics>(fallbackDiagnostics);
  const [events, setEvents] = useState<UiSessionEvent[]>([]);
  const [hudState, setHudState] = useState("ready");
  const [outputMode, setOutputMode] = useState("auto-insert");
  const [activationMode, setActivationMode] = useState("push-to-talk");

  useEffect(() => {
    invoke<UiSettings>("get_voice_input_settings")
      .then((value) => {
        setSettings(value);
        setOutputMode(value.output_mode);
        setActivationMode(value.activation_mode);
      })
      .catch(() => setSettings(fallbackSettings));
    invoke<UiDiagnostics>("get_voice_input_diagnostics")
      .then(setDiagnostics)
      .catch(() => setDiagnostics(fallbackDiagnostics));
    invoke<UiSessionEvent[]>("get_mock_session_events")
      .then(setEvents)
      .catch(() => setEvents([]));
  }, []);

  const latestPartial = [...events].reverse().find((event: UiSessionEvent) => event.text)?.text ?? "辨識中的 partial transcript 會顯示在這裡";
  const endpointHost = settings.endpoint_host || diagnostics.endpoint_host;

  return (
    <main className="app-shell">
      <section className={`hud ${hudState}`} aria-label="Voice input HUD">
        <div className="hud-header">
          <div>
            <span className="pill">{hudState}</span>
            <h1>Nyvox Voice Input</h1>
            <p>Remote recognition endpoint: <strong>{endpointHost}</strong></p>
          </div>
          <div className="status-stack" aria-label="Runtime readiness">
            <span>{status(diagnostics.microphone_ready)} mic</span>
            <span>{status(diagnostics.accessibility_ready)} accessibility</span>
            <span>{diagnostics.provider_capability}</span>
          </div>
        </div>

        <div className="hud-body">
          <div className="waveform" aria-label="Live audio level waveform">
            <span /> <span /> <span /> <span /> <span />
          </div>
          <div>
            <p className="partial">
              {hudState === "recognizing" ? latestPartial : "Ready for push-to-talk test dictation. Runtime capture still needs signed app + permissions."}
            </p>
            <p className="muted">Mode: {activationMode} · Output: {outputMode} · Encoder: {diagnostics.selected_upload_encoder}</p>
          </div>
        </div>

        <div className="actions primary-actions">
          <button onClick={() => setHudState("recording")}>Preview recording</button>
          <button onClick={() => setHudState("recognizing")}>Preview partials</button>
          <button onClick={() => setHudState("rate-limited")}>Preview rate limit</button>
          <button onClick={() => setHudState("failed")}>Preview recovery</button>
        </div>
        {hudState === "rate-limited" && <p className="toast">Recognition paused by provider rate limit. HUD will show retry wait instead of silent delay.</p>}
        {hudState === "failed" && (
          <div className="recovery-card">
            <h2>Failure recovery</h2>
            <p>Final/partial text is preserved for copy or retry.</p>
            <textarea readOnly value="保存的辨識文字 / preserved transcript" />
            <div className="actions"><button>Copy</button><button>Retry Insert</button><button>Close</button></div>
          </div>
        )}
      </section>

      <section className="card onboarding">
        <h2>First-run onboarding</h2>
        <ol>
          <li>Remote recognition disclosure: audio is sent to {endpointHost}; raw audio retention is {settings.raw_audio_retention}.</li>
          <li>Recognition setup: endpoint, API key stored in Keychain, model, language profile, capability test.</li>
          <li>Permissions: Microphone, Accessibility, Input Monitoring.</li>
          <li>Hotkey setup: {settings.hotkey}; activation mode below.</li>
          <li>Test dictation exercises HUD, capture, recognition, post-processing, and output mode.</li>
        </ol>
      </section>

      <section className="grid settings-grid">
        <SettingsCard title="General status">
          <p>Onboarding: {settings.onboarding_complete ? "complete" : "pending"}</p>
          <p>Disclosure: {settings.remote_disclosure_acknowledged ? "acknowledged" : "required"}</p>
        </SettingsCard>
        <SettingsCard title="Recognition">
          <label>Endpoint<input value={settings.endpoint_base_url} readOnly /></label>
          <p>Credential source: {diagnostics.credential_source}</p>
          <p>Model: {settings.model}</p>
          <p>Language: {settings.language_profile}</p>
          <p>Partials: {settings.partial_transcripts ? "enabled" : "disabled"}</p>
          <p>Upload encoder: {diagnostics.selected_upload_encoder}</p>
          <p>Capability: {diagnostics.provider_capability}</p>
        </SettingsCard>
        <SettingsCard title="Input">
          <label>Activation mode
            <select value={activationMode} onChange={(event) => setActivationMode(event.currentTarget.value)}>
              <option value="push-to-talk">push-to-talk</option>
              <option value="toggle">toggle</option>
            </select>
          </label>
          <p>Hotkey: {settings.hotkey}</p>
          <p>Capture max: 60s · VAD silence: 700ms</p>
        </SettingsCard>
        <SettingsCard title="Output">
          <label>Output mode
            <select value={outputMode} onChange={(event) => setOutputMode(event.currentTarget.value)}>
              <option value="auto-insert">auto-insert</option>
              <option value="clipboard-only">clipboard-only</option>
              <option value="preview-first" disabled>preview-first (future)</option>
            </select>
          </label>
          <p>CGEvent Unicode primary; pasteboard fallback requires explicit recovery action.</p>
        </SettingsCard>
        <SettingsCard title="Privacy">
          <p>Audio sent to: {endpointHost}</p>
          <p>API keys: macOS Keychain / NYVOX_API_KEY dev badge.</p>
          <p>Raw-audio retention: off by default.</p>
        </SettingsCard>
        <SettingsCard title="Diagnostics">
          <p>Permissions: mic {status(diagnostics.microphone_ready)}, accessibility {status(diagnostics.accessibility_ready)}, input monitoring {status(diagnostics.input_monitoring_ready)}</p>
          <p>Network: {status(diagnostics.network_reachable)}</p>
          <p>Privacy safe diagnostics: {status(diagnostics.privacy_safe)}</p>
          <p>Last session: {diagnostics.last_session_status}</p>
        </SettingsCard>
        <SettingsCard title="Advanced / Future">
          <p>Preview editor, debug audio retention, full vocabulary manager, and advanced diagnostics are future/disabled surfaces.</p>
        </SettingsCard>
      </section>
    </main>
  );
}

function SettingsCard(props: { title: string; children: ReactNode }) {
  return <section className="card"><h2>{props.title}</h2>{props.children}</section>;
}

function status(value: boolean) {
  return value ? "ready" : "blocked";
}

export default App;
