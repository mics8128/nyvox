import { useCallback, useEffect, useRef, useState } from "react";
import {
  discoverModels,
  getSettings,
  resolveRecognitionConnection,
  saveApiKey,
  saveFallbackModel,
  savePathPreference,
  saveRecognitionPrompt,
  saveRecognitionSettings,
} from "../lib/api";
import type {
  ConnectionTestResult,
  DiscoverModelsResult,
  ModelChoice,
  UiSettings,
} from "../lib/types";

// Default language guidance shown as the Prompts placeholder. The field is
// seeded with a Traditional-Chinese hint by the backend; an empty field sends no
// prompt (and therefore no language hint) to the provider.
const PROMPT_PLACEHOLDER = "繁體中文，可中英混合；可加入專有名詞、語氣或格式指引…";
const DEFAULT_OPENAI_ENDPOINT = "https://api.openai.com/v1";
// Debounce for the reactive validate-and-discover cascade.
const REACTIVE_DELAY_MS = 600;

type Pill = { kind: "idle" | "checking" | "ok" | "warn" | "error"; text: string };

// Catalog-backed, reactive OpenAI-compatible recognition setup. Used in both the
// onboarding wizard and the Recognition settings section. Entering the API key
// reactively validates it and discovers models via GET /v1/models; the model is
// chosen from a dropdown; the connection result is shown in plain language. The
// API key is written to the credential store by the backend and never prefilled
// or read back into JS.
export function RecognitionForm(props: {
  settings: UiSettings;
  credentialPresent: boolean;
  onSaved: (updated: UiSettings) => void;
}) {
  const { settings, credentialPresent, onSaved } = props;
  const [custom, setCustom] = useState(settings.custom_endpoint);
  const [endpoint, setEndpoint] = useState(settings.endpoint_base_url);
  const [model, setModel] = useState(settings.model);
  const [apiKey, setApiKey] = useState("");
  const [prompt, setPrompt] = useState(settings.prompt);

  const [models, setModels] = useState<ModelChoice[]>([]);
  const [discoveryUnavailable, setDiscoveryUnavailable] = useState(false);
  const [pill, setPill] = useState<Pill>({ kind: "idle", text: "尚未連線" });
  const [result, setResult] = useState<ConnectionTestResult | null>(null);
  const [warnings, setWarnings] = useState<string[]>([]);

  const debounce = useRef<ReturnType<typeof setTimeout> | null>(null);

  // The single reactive cascade: persist key (when entered) + endpoint + model,
  // discover models (auth + reachability + list), then resolve capability and
  // persist the profile. Surfaces a live pill and a plain-language result.
  const runCascade = useCallback(
    async (nextEndpoint: string, nextModel: string, nextCustom: boolean) => {
      const ep = nextEndpoint.trim();
      let md = nextModel.trim();
      if (ep === "" || md === "") {
        setPill({ kind: "idle", text: "請先填入端點與模型" });
        return;
      }
      setPill({ kind: "checking", text: "連線中…" });
      setResult(null);
      setWarnings([]);
      try {
        const key = apiKey.trim();
        if (key !== "") {
          await saveApiKey(key);
          setApiKey("");
        }
        const updated = await saveRecognitionSettings(ep, md, nextCustom);
        onSaved(updated);

        // OpenAI uses a catalog-filtered dropdown from /v1/models; custom
        // endpoints use manual model entry, so skip discovery there.
        if (!nextCustom) {
          const discovery: DiscoverModelsResult = await discoverModels();
          setDiscoveryUnavailable(discovery.discovery_unavailable);
          if (discovery.ok) {
            setModels(discovery.models);
            // Don't resolve/persist a profile for a model the account can't use:
            // if the saved model isn't in the discovered list, switch to the
            // recommended available one before resolving.
            if (discovery.default_model && !discovery.models.some((m) => m.id === md)) {
              md = discovery.default_model;
              setModel(md);
              onSaved(await saveRecognitionSettings(ep, md, nextCustom));
            }
          } else if (!discovery.discovery_unavailable) {
            setPill({ kind: "error", text: discovery.message });
            return;
          }
        } else {
          setModels([]);
          setDiscoveryUnavailable(false);
        }

        const resolved = await resolveRecognitionConnection();
        setResult(resolved);
        setWarnings(resolved.warnings);
        if (resolved.ok) {
          setPill({ kind: "ok", text: resolved.message });
          // Re-read settings so the profile-derived controls (path preference,
          // fallback model) reflect the freshly persisted profile.
          onSaved(await getSettings());
        } else {
          setPill({ kind: "error", text: resolved.message });
        }
      } catch (e) {
        setPill({ kind: "error", text: String(e) });
      }
    },
    [apiKey, onSaved],
  );

  function scheduleCascade(nextEndpoint: string, nextModel: string, nextCustom: boolean) {
    if (debounce.current) clearTimeout(debounce.current);
    debounce.current = setTimeout(() => {
      void runCascade(nextEndpoint, nextModel, nextCustom);
    }, REACTIVE_DELAY_MS);
  }

  useEffect(() => () => {
    if (debounce.current) clearTimeout(debounce.current);
  }, []);

  function onKeyBlur() {
    if (apiKey.trim() === "" && !credentialPresent) return;
    void runCascade(endpoint, model, custom);
  }

  function onToggleCustom(next: boolean) {
    setCustom(next);
    const nextEndpoint = next ? endpoint : DEFAULT_OPENAI_ENDPOINT;
    if (!next) setEndpoint(DEFAULT_OPENAI_ENDPOINT);
    scheduleCascade(nextEndpoint, model, next);
  }

  function onSelectModel(id: string) {
    setModel(id);
    void runCascade(endpoint, id, custom);
  }

  async function onPathPreference(preference: "robust" | "realtime") {
    onSaved(await savePathPreference(preference));
  }

  async function onFallbackModel(value: string) {
    onSaved(await saveFallbackModel(value));
  }

  async function onPromptBlur() {
    onSaved(await saveRecognitionPrompt(prompt));
  }

  const profile = settings.profile;
  // OpenAI: catalog-filtered dropdown. Custom endpoint: manual model entry.
  const useDropdown = !custom && models.length > 0 && !discoveryUnavailable;

  return (
    <div className="rec-form">
      <div className="form-row">
        <span>Provider</span>
        <div className="seg">
          <button
            className={!custom ? "seg-item active" : "seg-item"}
            onClick={() => onToggleCustom(false)}
          >
            OpenAI（預設）
          </button>
          <button
            className={custom ? "seg-item active" : "seg-item"}
            onClick={() => onToggleCustom(true)}
          >
            自訂端點
          </button>
        </div>
      </div>

      {custom && (
        <label className="form-row">
          <span>Endpoint base URL</span>
          <input
            type="url"
            value={endpoint}
            placeholder="https://api.openai.com/v1"
            onChange={(e) => setEndpoint(e.currentTarget.value)}
            onBlur={() => void runCascade(endpoint, model, custom)}
            spellCheck={false}
            autoCapitalize="off"
          />
        </label>
      )}

      <label className="form-row">
        <span>API key</span>
        <input
          type="password"
          value={apiKey}
          placeholder={credentialPresent ? "已儲存（輸入以取代）" : custom ? "（本機代理可留空）" : "sk-…"}
          onChange={(e) => setApiKey(e.currentTarget.value)}
          onBlur={onKeyBlur}
          spellCheck={false}
          autoCapitalize="off"
          autoComplete="off"
        />
      </label>

      <div className="form-row">
        <span>Connection</span>
        <span className={`status-pill pill-${pill.kind}`}>
          {pill.kind === "checking" ? "● " : ""}
          {pill.text}
        </span>
      </div>

      <label className="form-row">
        <span>Model</span>
        {useDropdown ? (
          <select value={model} onChange={(e) => onSelectModel(e.currentTarget.value)}>
            {models.find((m) => m.id === model) ? null : (
              <option value={model}>{model}（目前）</option>
            )}
            {models.map((m) => (
              <option key={m.id} value={m.id}>
                {modelLabel(m)}
              </option>
            ))}
          </select>
        ) : (
          <input
            type="text"
            value={model}
            placeholder="gpt-4o-mini-transcribe"
            onChange={(e) => setModel(e.currentTarget.value)}
            onBlur={() => void runCascade(endpoint, model, custom)}
            spellCheck={false}
            autoCapitalize="off"
          />
        )}
      </label>
      {custom ? (
        <p className="form-hint">自訂端點請手動輸入模型名稱（已知名稱直接套用能力，否則以行為偵測判斷）。</p>
      ) : discoveryUnavailable ? (
        <p className="form-hint">此端點未提供 /v1/models 清單，請手動輸入模型（將以行為偵測判斷能力）。</p>
      ) : null}

      {/* Path preference: shown only when more than one path is proven. */}
      {profile.offers_path_choice && (
        <div className="form-row">
          <span>Experience</span>
          <div className="seg">
            <button
              className={settings.path_preference === "robust" ? "seg-item active" : "seg-item"}
              onClick={() => void onPathPreference("robust")}
            >
              穩定優先
            </button>
            <button
              className={settings.path_preference === "realtime" ? "seg-item active" : "seg-item"}
              onClick={() => void onPathPreference("realtime")}
            >
              即時優先
            </button>
          </div>
        </div>
      )}

      {/* Fallback model: shown only for realtime-only primary models. */}
      {profile.realtime_only && (
        <>
          <label className="form-row">
            <span>Fallback model</span>
            <input
              type="text"
              value={settings.fallback_model}
              placeholder="gpt-4o-mini-transcribe"
              onChange={(e) => void onFallbackModel(e.currentTarget.value)}
              spellCheck={false}
              autoCapitalize="off"
            />
          </label>
          <p className="form-hint">
            此模型為即時專用（無 batch 路徑）。若即時串流中斷，將以備援模型透過 batch 重新辨識。
          </p>
        </>
      )}

      <label className="form-row">
        <span>Prompts</span>
        <textarea
          className="form-prompt"
          value={prompt}
          placeholder={PROMPT_PLACEHOLDER}
          rows={2}
          onChange={(e) => setPrompt(e.currentTarget.value)}
          onBlur={onPromptBlur}
          spellCheck={false}
        />
      </label>
      <p className="form-hint">
        給辨識模型的額外指引（語言、專有名詞、語氣）。預設已帶入繁體中文提示，留空則不送出 prompt。
      </p>

      <p className="form-hint">
        API key 會存進 {settings.credential_store_label}，不會離開本機，也不會顯示回畫面。
      </p>

      {result && warnings.length > 0 && (
        <ul className="test-warnings">
          {warnings.map((w, i) => (
            <li key={i}>{w}</li>
          ))}
        </ul>
      )}
    </div>
  );
}

function modelLabel(m: ModelChoice): string {
  if (!m.in_catalog) return `${m.id}（未知）`;
  const tags = [m.speed_hint, m.streaming_hint].filter((t) => t).join(" · ");
  const star = m.recommended ? "★ " : "";
  return tags ? `${star}${m.id} · ${tags}` : `${star}${m.id}`;
}
