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
import { useT, type Translate } from "../i18n";
import { errorMessageFrom, resultMessage } from "../lib/errors";

const DEFAULT_OPENAI_ENDPOINT = "https://api.openai.com/v1";
// Debounce for the reactive validate-and-discover cascade.
const REACTIVE_DELAY_MS = 600;
const CONNECTION_TIMEOUT_MS = 20_000;
const CONNECTION_TIMEOUT_CODE = "connection-timeout";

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
  const t = useT();
  const [custom, setCustom] = useState(settings.custom_endpoint);
  const [endpoint, setEndpoint] = useState(settings.endpoint_base_url);
  const [model, setModel] = useState(settings.model);
  const [apiKey, setApiKey] = useState("");
  const [prompt, setPrompt] = useState(settings.prompt);

  const [models, setModels] = useState<ModelChoice[]>([]);
  const [discoveryUnavailable, setDiscoveryUnavailable] = useState(false);
  const [pill, setPill] = useState<Pill>({ kind: "idle", text: t("recform.connection.notConnected") });
  const [result, setResult] = useState<ConnectionTestResult | null>(null);
  const [warnings, setWarnings] = useState<string[]>([]);

  const debounce = useRef<ReturnType<typeof setTimeout> | null>(null);
  const requestSeq = useRef(0);
  const mounted = useRef(true);

  function connectionTimedOut(error: unknown) {
    return error instanceof Error && error.message === CONNECTION_TIMEOUT_CODE;
  }

  function resolveWithTimeout(): Promise<ConnectionTestResult> {
    return Promise.race([
      resolveRecognitionConnection(),
      new Promise<ConnectionTestResult>((_, reject) => {
        window.setTimeout(() => reject(new Error(CONNECTION_TIMEOUT_CODE)), CONNECTION_TIMEOUT_MS);
      }),
    ]);
  }

  // The single reactive cascade: persist key (when entered) + endpoint + model,
  // discover models (auth + reachability + list), then resolve capability and
  // persist the profile. Surfaces a live pill and a plain-language result.
  const runCascade = useCallback(
    async (nextEndpoint: string, nextModel: string, nextCustom: boolean) => {
      const seq = ++requestSeq.current;
      const active = () => mounted.current && seq === requestSeq.current;
      const ep = nextEndpoint.trim();
      let md = nextModel.trim();
      if (ep === "" || md === "") {
        if (!active()) return;
        setPill({ kind: "idle", text: t("recform.connection.fillEndpointModel") });
        return;
      }
      setPill({ kind: "checking", text: t("recform.connection.connecting") });
      setResult(null);
      setWarnings([]);
      try {
        const key = apiKey.trim();
        if (key !== "") {
          await saveApiKey(key);
          if (!active()) return;
          setApiKey("");
        }
        const updated = await saveRecognitionSettings(ep, md, nextCustom);
        if (!active()) return;
        onSaved(updated);

        // OpenAI uses a catalog-filtered dropdown from /v1/models; custom
        // endpoints use manual model entry, so skip discovery there.
        if (!nextCustom) {
          const discovery: DiscoverModelsResult = await discoverModels();
          if (!active()) return;
          setDiscoveryUnavailable(discovery.discovery_unavailable);
          if (discovery.ok) {
            setModels(discovery.models);
            // Don't resolve/persist a profile for a model the account can't use:
            // if the saved model isn't in the discovered list, switch to the
            // recommended available one before resolving.
            if (discovery.default_model && !discovery.models.some((m) => m.id === md)) {
              md = discovery.default_model;
              setModel(md);
              const refreshed = await saveRecognitionSettings(ep, md, nextCustom);
              if (!active()) return;
              onSaved(refreshed);
            }
          } else if (!discovery.discovery_unavailable) {
            setPill({ kind: "error", text: resultMessage(discovery.message, t) });
            return;
          }
        } else {
          setModels([]);
          setDiscoveryUnavailable(false);
        }

        const resolved = await resolveWithTimeout();
        if (!active()) return;
        setResult(resolved);
        setWarnings(resolved.warnings);
        if (resolved.ok) {
          setPill({ kind: "ok", text: resultMessage(resolved.message, t) });
          // Re-read settings so the profile-derived controls (path preference,
          // fallback model) reflect the freshly persisted profile.
          const refreshed = await getSettings();
          if (!active()) return;
          onSaved(refreshed);
        } else {
          setPill({ kind: "error", text: resultMessage(resolved.message, t) });
        }
      } catch (e) {
        if (!active()) return;
        setPill({
          kind: "error",
          text: connectionTimedOut(e)
            ? t("recform.connection.timeout")
            : errorMessageFrom(e, t),
        });
      }
    },
    [apiKey, onSaved, t],
  );

  const saveDraft = useCallback(
    async (nextEndpoint: string, nextModel: string, nextCustom: boolean) => {
      const seq = ++requestSeq.current;
      const active = () => mounted.current && seq === requestSeq.current;
      const ep = nextEndpoint.trim();
      const md = nextModel.trim();
      if (ep === "" || md === "") {
        if (!active()) return;
        setPill({ kind: "idle", text: t("recform.connection.fillEndpointModel") });
        return;
      }
      try {
        const key = apiKey.trim();
        if (key !== "") {
          await saveApiKey(key);
          if (!active()) return;
          setApiKey("");
        }
        const updated = await saveRecognitionSettings(ep, md, nextCustom);
        if (!active()) return;
        onSaved(updated);
        setResult(null);
        setWarnings([]);
        setPill({ kind: "warn", text: t("recform.connection.savedNeedsTest") });
      } catch (e) {
        if (!active()) return;
        setPill({ kind: "error", text: errorMessageFrom(e, t) });
      }
    },
    [apiKey, onSaved, t],
  );

  function scheduleCascade(nextEndpoint: string, nextModel: string, nextCustom: boolean) {
    if (debounce.current) clearTimeout(debounce.current);
    debounce.current = setTimeout(() => {
      void runCascade(nextEndpoint, nextModel, nextCustom);
    }, REACTIVE_DELAY_MS);
  }

  useEffect(() => () => {
    mounted.current = false;
    requestSeq.current += 1;
    if (debounce.current) clearTimeout(debounce.current);
  }, []);

  useEffect(() => {
    const cancelPendingOnWindowBlur = () => {
      if (debounce.current) clearTimeout(debounce.current);
      requestSeq.current += 1;
      setPill((current) =>
        current.kind === "checking"
          ? { kind: "idle", text: t("recform.connection.notConnected") }
          : current,
      );
    };
    window.addEventListener("blur", cancelPendingOnWindowBlur);
    return () => window.removeEventListener("blur", cancelPendingOnWindowBlur);
  }, [t]);

  function runCascadeAfterFieldBlur() {
    window.setTimeout(() => {
      if (document.hasFocus()) {
        if (custom) {
          void saveDraft(endpoint, model, custom);
        } else {
          void runCascade(endpoint, model, custom);
        }
      }
    }, 0);
  }

  function onKeyBlur() {
    if (apiKey.trim() === "" && !credentialPresent) return;
    runCascadeAfterFieldBlur();
  }

  function onToggleCustom(next: boolean) {
    setCustom(next);
    const nextEndpoint = next ? endpoint : DEFAULT_OPENAI_ENDPOINT;
    if (!next) setEndpoint(DEFAULT_OPENAI_ENDPOINT);
    if (next) {
      void saveDraft(nextEndpoint, model, next);
    } else {
      scheduleCascade(nextEndpoint, model, next);
    }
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
        <span>{t("recform.provider")}</span>
        <div className="seg">
          <button
            className={!custom ? "seg-item active" : "seg-item"}
            onClick={() => onToggleCustom(false)}
          >
            {t("recform.provider.openai")}
          </button>
          <button
            className={custom ? "seg-item active" : "seg-item"}
            onClick={() => onToggleCustom(true)}
          >
            {t("recform.provider.custom")}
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
            onBlur={runCascadeAfterFieldBlur}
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
          placeholder={
            credentialPresent
              ? t("recform.apiKey.savedReplace")
              : custom
                ? t("recform.apiKey.localProxy")
                : "sk-…"
          }
          onChange={(e) => setApiKey(e.currentTarget.value)}
          onBlur={onKeyBlur}
          spellCheck={false}
          autoCapitalize="off"
          autoComplete="off"
        />
      </label>

      <div className="form-row">
        <span>Connection</span>
        <div className="connection-controls">
          <span className={`status-pill pill-${pill.kind}`}>
            {pill.kind === "checking" ? "● " : ""}
            {pill.text}
          </span>
          <button
            className="primary"
            type="button"
            disabled={pill.kind === "checking"}
            onClick={() => void runCascade(endpoint, model, custom)}
          >
            {t("recform.connection.test")}
          </button>
        </div>
      </div>

      <label className="form-row">
        <span>Model</span>
        {useDropdown ? (
          <select value={model} onChange={(e) => onSelectModel(e.currentTarget.value)}>
            {models.find((m) => m.id === model) ? null : (
              <option value={model}>{t("recform.model.current", { model })}</option>
            )}
            {models.map((m) => (
              <option key={m.id} value={m.id}>
                {modelLabel(m, t)}
              </option>
            ))}
          </select>
        ) : (
          <input
            type="text"
            value={model}
            placeholder="gpt-4o-mini-transcribe"
            onChange={(e) => setModel(e.currentTarget.value)}
            onBlur={runCascadeAfterFieldBlur}
            spellCheck={false}
            autoCapitalize="off"
          />
        )}
      </label>
      {custom ? (
        <p className="form-hint">{t("recform.hint.customModel")}</p>
      ) : discoveryUnavailable ? (
        <p className="form-hint">{t("recform.hint.noDiscovery")}</p>
      ) : null}

      {/* Path preference: shown only when more than one path is proven. */}
      {profile.offers_path_choice && (
        <div className="form-row">
          <span>{t("recform.experience")}</span>
          <div className="seg">
            <button
              className={settings.path_preference === "robust" ? "seg-item active" : "seg-item"}
              onClick={() => void onPathPreference("robust")}
            >
              {t("recform.experience.robust")}
            </button>
            <button
              className={settings.path_preference === "realtime" ? "seg-item active" : "seg-item"}
              onClick={() => void onPathPreference("realtime")}
            >
              {t("recform.experience.realtime")}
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
          <p className="form-hint">{t("recform.fallbackHint")}</p>
        </>
      )}

      <label className="form-row">
        <span>{t("recform.prompts")}</span>
        <textarea
          className="form-prompt"
          value={prompt}
          placeholder={t("recform.prompt.placeholder")}
          rows={2}
          onChange={(e) => setPrompt(e.currentTarget.value)}
          onBlur={onPromptBlur}
          spellCheck={false}
        />
      </label>
      <p className="form-hint">{t("recform.prompt.hint")}</p>

      <p className="form-hint">
        {t("recform.credential.hint", { store: settings.credential_store_label })}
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

function modelLabel(m: ModelChoice, t: Translate): string {
  if (!m.in_catalog) return t("recform.model.unknownTag", { model: m.id });
  const tags = [m.speed_hint, m.streaming_hint].filter((tag) => tag).join(" · ");
  const star = m.recommended ? "★ " : "";
  return tags ? `${star}${m.id} · ${tags}` : `${star}${m.id}`;
}
