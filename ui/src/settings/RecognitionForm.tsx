import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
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
import { Button, cx, SegmentedControl, Select, SelectItem, TextInput, Textarea } from "./components";

// Map the live connection pill kind to themed styling.
const PILL_CLASS: Record<Pill["kind"], string> = {
  idle: "text-text-muted",
  checking: "text-text-muted",
  ok: "border border-ok/30 bg-ok-soft text-ok",
  warn: "text-warn",
  error: "border border-bad/30 bg-bad-soft text-bad",
};

// Stacked label + control row used throughout the recognition form.
function FormRow(props: { label: string; htmlFor?: string; children: ReactNode }) {
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <label className="text-sm text-text-muted" htmlFor={props.htmlFor}>
        {props.label}
      </label>
      {props.children}
    </div>
  );
}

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
    <div className="flex flex-col gap-3">
      <div className="flex min-w-0 flex-col gap-1">
        <span className="text-sm text-text-muted">{t("recform.provider")}</span>
        <SegmentedControl<"openai" | "custom">
          aria-label={t("recform.provider")}
          value={custom ? "custom" : "openai"}
          onChange={(next) => onToggleCustom(next === "custom")}
          options={[
            { value: "openai", label: t("recform.provider.openai") },
            { value: "custom", label: t("recform.provider.custom") },
          ]}
        />
      </div>

      {custom && (
        <FormRow label="Endpoint base URL" htmlFor="rec-endpoint">
          <TextInput
            id="rec-endpoint"
            type="url"
            value={endpoint}
            placeholder="https://api.openai.com/v1"
            onChange={(e) => setEndpoint(e.currentTarget.value)}
            onBlur={runCascadeAfterFieldBlur}
            spellCheck={false}
            autoCapitalize="off"
          />
        </FormRow>
      )}

      <FormRow label="API key" htmlFor="rec-api-key">
        <TextInput
          id="rec-api-key"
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
      </FormRow>

      <div className="flex min-w-0 flex-col gap-1">
        <span className="text-sm text-text-muted">Connection</span>
        <div className="flex max-w-full flex-wrap items-start gap-2">
          <span
            className={cx(
              "inline-flex max-w-full items-start break-words rounded-lg px-2.5 py-1.5 text-sm leading-snug",
              PILL_CLASS[pill.kind],
            )}
          >
            {pill.kind === "checking" ? "● " : ""}
            {pill.text}
          </span>
          <Button
            type="button"
            disabled={pill.kind === "checking"}
            onClick={() => void runCascade(endpoint, model, custom)}
          >
            {t("recform.connection.test")}
          </Button>
        </div>
      </div>

      <FormRow label="Model" htmlFor="rec-model">
        {useDropdown ? (
          <Select id="rec-model" aria-label="Model" value={model} onValueChange={onSelectModel}>
            {model && !models.some((m) => m.id === model) ? (
              <SelectItem value={model}>{t("recform.model.current", { model })}</SelectItem>
            ) : null}
            {models.map((m) => (
              <SelectItem key={m.id} value={m.id}>
                {modelLabel(m, t)}
              </SelectItem>
            ))}
          </Select>
        ) : (
          <TextInput
            id="rec-model"
            type="text"
            value={model}
            placeholder="gpt-4o-mini-transcribe"
            onChange={(e) => setModel(e.currentTarget.value)}
            onBlur={runCascadeAfterFieldBlur}
            spellCheck={false}
            autoCapitalize="off"
          />
        )}
      </FormRow>
      {custom ? (
        <p className="m-0 text-xs text-text-faint">{t("recform.hint.customModel")}</p>
      ) : discoveryUnavailable ? (
        <p className="m-0 text-xs text-text-faint">{t("recform.hint.noDiscovery")}</p>
      ) : null}

      {/* Path preference: shown only when more than one path is proven. */}
      {profile.offers_path_choice && (
        <div className="flex min-w-0 flex-col gap-1">
          <span className="text-sm text-text-muted">{t("recform.experience")}</span>
          <SegmentedControl<"robust" | "realtime">
            aria-label={t("recform.experience")}
            value={settings.path_preference === "realtime" ? "realtime" : "robust"}
            onChange={(next) => void onPathPreference(next)}
            options={[
              { value: "robust", label: t("recform.experience.robust") },
              { value: "realtime", label: t("recform.experience.realtime") },
            ]}
          />
        </div>
      )}

      {/* Fallback model: shown only for realtime-only primary models. */}
      {profile.realtime_only && (
        <>
          <FormRow label="Fallback model" htmlFor="rec-fallback">
            <TextInput
              id="rec-fallback"
              type="text"
              value={settings.fallback_model}
              placeholder="gpt-4o-mini-transcribe"
              onChange={(e) => void onFallbackModel(e.currentTarget.value)}
              spellCheck={false}
              autoCapitalize="off"
            />
          </FormRow>
          <p className="m-0 text-xs text-text-faint">{t("recform.fallbackHint")}</p>
        </>
      )}

      <FormRow label={t("recform.prompts")} htmlFor="rec-prompt">
        <Textarea
          id="rec-prompt"
          value={prompt}
          placeholder={t("recform.prompt.placeholder")}
          rows={2}
          onChange={(e) => setPrompt(e.currentTarget.value)}
          onBlur={onPromptBlur}
          spellCheck={false}
        />
      </FormRow>
      <p className="m-0 text-xs text-text-faint">{t("recform.prompt.hint")}</p>

      <p className="m-0 text-xs text-text-faint">
        {t("recform.credential.hint", { store: settings.credential_store_label })}
      </p>

      {result && warnings.length > 0 && (
        <ul className="m-0 list-disc pl-[18px] text-xs text-text-muted">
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
