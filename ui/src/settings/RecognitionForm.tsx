import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import {
  connectRecognition,
  saveApiKey,
  saveFallbackModel,
  savePathPreference,
  saveRecognitionPrompt,
  saveRecognitionSettings,
} from "../lib/api";
import type { ConnectionTestResult, ModelChoice, UiSettings } from "../lib/types";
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
// Frontend safety net: even though each backend step is bounded, never let the
// UI sit on "Connecting…" forever if the single call doesn't settle.
const CONNECT_TIMEOUT_MS = 20_000;
const CONNECT_TIMEOUT_CODE = "connection-timeout";

function withTimeout<T>(promise: Promise<T>): Promise<T> {
  return Promise.race([
    promise,
    new Promise<T>((_, reject) =>
      window.setTimeout(() => reject(new Error(CONNECT_TIMEOUT_CODE)), CONNECT_TIMEOUT_MS),
    ),
  ]);
}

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

  const latestRun = useRef(0);
  const mounted = useRef(true);

  // Single-flight connect: ONE awaited backend call (`connect_recognition`)
  // persists the key + endpoint/model, discovers models, and resolves capability.
  // A run only no-ops when a newer run supersedes it — and that newer run sets
  // the terminal pill — so the pill can never get stuck on "Connecting…".
  const connect = useCallback(
    async (nextEndpoint: string, nextModel: string, nextCustom: boolean) => {
      const ep = nextEndpoint.trim();
      const md = nextModel.trim();
      if (ep === "" || md === "") {
        setPill({ kind: "idle", text: t("recform.connection.fillEndpointModel") });
        return;
      }
      const runId = ++latestRun.current;
      const current = () => mounted.current && runId === latestRun.current;
      setPill({ kind: "checking", text: t("recform.connection.connecting") });
      setResult(null);
      setWarnings([]);
      try {
        const key = apiKey.trim();
        const res = await withTimeout(
          connectRecognition({
            endpointBaseUrl: ep,
            model: md,
            customEndpoint: nextCustom,
            apiKey: key === "" ? undefined : key,
          }),
        );
        if (!current()) return;
        if (key !== "") setApiKey("");
        onSaved(res.settings);
        setModel(res.settings.model);
        setModels(res.models);
        setDiscoveryUnavailable(res.discovery_unavailable);
        setResult(res.connection);
        setWarnings(res.connection.warnings);
        setPill({
          kind: res.connection.ok ? "ok" : "error",
          text: resultMessage(res.connection.message, t),
        });
      } catch (e) {
        if (!current()) return;
        setPill({
          kind: "error",
          text:
            e instanceof Error && e.message === CONNECT_TIMEOUT_CODE
              ? t("recform.connection.timeout")
              : errorMessageFrom(e, t),
        });
      }
    },
    [apiKey, onSaved, t],
  );

  // Custom endpoints use manual model entry, so a field blur just persists the
  // draft (key + endpoint/model) without probing; the user runs Test explicitly.
  const saveOnly = useCallback(
    async (nextEndpoint: string, nextModel: string, nextCustom: boolean) => {
      const ep = nextEndpoint.trim();
      const md = nextModel.trim();
      if (ep === "" || md === "") {
        setPill({ kind: "idle", text: t("recform.connection.fillEndpointModel") });
        return;
      }
      const runId = ++latestRun.current;
      const current = () => mounted.current && runId === latestRun.current;
      try {
        const key = apiKey.trim();
        if (key !== "") {
          await saveApiKey(key);
          if (!current()) return;
          setApiKey("");
        }
        const updated = await saveRecognitionSettings(ep, md, nextCustom);
        if (!current()) return;
        onSaved(updated);
        setResult(null);
        setWarnings([]);
        setPill({ kind: "warn", text: t("recform.connection.savedNeedsTest") });
      } catch (e) {
        if (!current()) return;
        setPill({ kind: "error", text: errorMessageFrom(e, t) });
      }
    },
    [apiKey, onSaved, t],
  );

  // On unmount, supersede any in-flight run so it cannot touch state afterwards.
  useEffect(
    () => () => {
      mounted.current = false;
      latestRun.current += 1;
    },
    [],
  );

  // Defer so a click that moved focus (e.g. the Test button) wins first; skip
  // when the window itself lost focus. Custom = save-only; OpenAI = connect.
  function onFieldBlur() {
    window.setTimeout(() => {
      if (!document.hasFocus()) return;
      if (custom) void saveOnly(endpoint, model, custom);
      else void connect(endpoint, model, custom);
    }, 0);
  }

  function onKeyBlur() {
    if (apiKey.trim() === "" && !credentialPresent) return;
    onFieldBlur();
  }

  function onToggleCustom(next: boolean) {
    setCustom(next);
    const nextEndpoint = next ? endpoint : DEFAULT_OPENAI_ENDPOINT;
    if (!next) setEndpoint(DEFAULT_OPENAI_ENDPOINT);
    if (next) void saveOnly(nextEndpoint, model, next);
    else void connect(nextEndpoint, model, next);
  }

  function onSelectModel(id: string) {
    setModel(id);
    void connect(endpoint, id, custom);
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
        <FormRow label={t("recform.endpoint.label")} htmlFor="rec-endpoint">
          <TextInput
            id="rec-endpoint"
            type="url"
            value={endpoint}
            placeholder="https://api.openai.com/v1"
            onChange={(e) => setEndpoint(e.currentTarget.value)}
            onBlur={onFieldBlur}
            spellCheck={false}
            autoCapitalize="off"
          />
        </FormRow>
      )}

      <FormRow label={t("recform.apiKey.label")} htmlFor="rec-api-key">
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
        <span className="text-sm text-text-muted">{t("recform.connection.label")}</span>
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
            onClick={() => void connect(endpoint, model, custom)}
          >
            {t("recform.connection.test")}
          </Button>
        </div>
      </div>

      <FormRow label={t("recform.model.label")} htmlFor="rec-model">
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
            onBlur={onFieldBlur}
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
          <FormRow label={t("recform.fallback.label")} htmlFor="rec-fallback">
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
