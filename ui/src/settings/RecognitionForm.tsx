import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import {
  discoverModels,
  getSettings,
  saveApiKey,
  savePathPreference,
  saveRecognitionPrompt,
  saveRecognitionSettings,
  testRecognitionConnection,
} from "../lib/api";
import type { ConnectionTestResult, ModelChoice, UiSettings } from "../lib/types";
import { useT, type Translate } from "../i18n";
import { errorMessageFrom, resultMessage } from "../lib/errors";
import { Button, cx, Select, SelectItem, TextInput, Textarea } from "./components";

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
const CONNECT_TIMEOUT_MS = 15_000;
const CONNECT_FLOW_MARKER = "runtime-api-v1";

type Pill = { kind: "idle" | "checking" | "ok" | "warn" | "error"; text: string };

// OpenAI-compatible recognition setup. Used in both the onboarding wizard and
// the Recognition settings section. Field edits save settings only; the Test
// button explicitly verifies that the frontend-to-Tauri command path returns.
// The API key is written to the credential store by the backend and never
// prefilled or read back into JS.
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
  const [connectElapsed, setConnectElapsed] = useState(0);

  const latestRun = useRef(0);
  const latestSave = useRef(0);
  const mounted = useRef(true);
  const pillKind = useRef<Pill["kind"]>(pill.kind);
  const skipNextBlurSave = useRef(false);

  useEffect(() => {
    pillKind.current = pill.kind;
  }, [pill.kind]);

  // Explicit connection test sequence: save settings, optionally save key, read
  // settings back, then run model discovery for the OpenAI provider path.
  const connect = useCallback(
    async (nextEndpoint: string, nextModel: string, nextCustom: boolean) => {
      const ep = nextEndpoint.trim();
      const md = nextModel.trim();
      if (ep === "" || md === "") {
        setPill({ kind: "idle", text: t("recform.connection.fillEndpointModel") });
        return;
      }
      const runId = ++latestRun.current;
      void runId;
      setConnectElapsed(0);
      setPill({ kind: "checking", text: t("recform.connection.connecting") });
      setResult(null);
      setWarnings([]);
      try {
        setPill({ kind: "checking", text: "保存設定…" });
        await saveRecognitionSettings(ep, md, nextCustom);
        if (apiKey.trim() !== "") {
          setPill({ kind: "checking", text: "保存金鑰…" });
          await saveApiKey(apiKey.trim());
          setApiKey("");
        }
        setPill({ kind: "checking", text: "讀回設定…" });
        const updated = await getSettings();
        let discoveryNote = "discovery-skipped-custom";
        if (!nextCustom) {
          setPill({ kind: "checking", text: "讀取模型…" });
          const discovery = await discoverModels();
          discoveryNote = discovery.ok
            ? `discovery-ok:${discovery.models.length}`
            : `discovery-failed:${discovery.error_code ?? "unknown"}`;
          setModels(discovery.models);
          setDiscoveryUnavailable(discovery.discovery_unavailable);
          if (!discovery.ok && !discovery.discovery_unavailable) {
            const res: ConnectionTestResult = {
              ok: false,
              classification: null,
              error_code: discovery.error_code,
              message: discovery.message,
              warnings: [discoveryNote],
              from_catalog: false,
            };
            setResult(res);
            setWarnings(res.warnings);
            setPill({ kind: "error", text: resultMessage(res.message, t) });
            return;
          }
        }
        onSaved(updated);
        setModel(updated.model);
        setPill({ kind: "checking", text: "測試通道…" });
        const res: ConnectionTestResult = await testRecognitionConnection();
        res.warnings = [
          "save-settings-ok",
          apiKey.trim() !== "" ? "save-key-ok" : "save-key-skipped",
          "get-settings-ok",
          discoveryNote,
          ...res.warnings,
        ];
        setResult(res);
        setWarnings(res.warnings);
        setPill({
          kind: res.ok ? "ok" : "error",
          text: resultMessage(res.message, t),
        });
      } catch (e) {
        setPill({ kind: "error", text: errorMessageFrom(e, t) });
      }
    },
    [apiKey, onSaved, t],
  );

  useEffect(() => {
    if (pill.kind !== "checking") return;
    const runAtArm = latestRun.current;
    setConnectElapsed(0);
    const intervalId = window.setInterval(() => {
      if (!mounted.current || latestRun.current !== runAtArm) return;
      setConnectElapsed((elapsed) => elapsed + 1);
    }, 1_000);
    const timeoutId = window.setTimeout(() => {
      if (!mounted.current || latestRun.current !== runAtArm) return;
      latestRun.current += 1;
      setPill({ kind: "error", text: t("recform.connection.timeout") });
    }, CONNECT_TIMEOUT_MS);
    return () => {
      window.clearInterval(intervalId);
      window.clearTimeout(timeoutId);
    };
  }, [pill.kind, t]);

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
      const runId = ++latestSave.current;
      const current = () => mounted.current && runId === latestSave.current;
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

  // Disabled while isolating the stuck connection button: even a save-only blur
  // can invoke Tauri before the Test click completes and freeze the JS timer.
  function onFieldBlur() {
    skipNextBlurSave.current = false;
  }

  function onKeyBlur() {
    void apiKey;
    void credentialPresent;
    onFieldBlur();
  }

  function onToggleCustom(next: boolean) {
    setCustom(next);
    const nextEndpoint = next ? endpoint : DEFAULT_OPENAI_ENDPOINT;
    if (!next) setEndpoint(DEFAULT_OPENAI_ENDPOINT);
    void saveOnly(nextEndpoint, model, next);
  }

  function onSelectModel(id: string) {
    setModel(id);
    void saveOnly(endpoint, id, custom);
  }

  async function onPathPreference(preference: "batch" | "sse" | "realtime") {
    onSaved(await savePathPreference(preference));
  }

  async function onPromptBlur() {
    onSaved(await saveRecognitionPrompt(prompt));
  }

  // OpenAI: catalog-filtered dropdown. Custom endpoint: manual model entry.
  const useDropdown = !custom && models.length > 0 && !discoveryUnavailable;

  return (
    <div className="flex flex-col gap-4">
      <FormRow label={t("recform.provider")} htmlFor="rec-provider">
        <div className="w-96 max-[520px]:w-full">
          <Select
            id="rec-provider"
            value={custom ? "custom" : "openai"}
            onValueChange={(next) => onToggleCustom(next === "custom")}
            aria-label={t("recform.provider")}
          >
            <SelectItem value="openai">{t("recform.provider.openai")}</SelectItem>
            <SelectItem value="custom">{t("recform.provider.custom")}</SelectItem>
          </Select>
        </div>
      </FormRow>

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

      <div className="flex min-w-0 flex-col gap-1.5">
        <span className="text-sm font-medium text-text-muted">{t("recform.connection.label")}</span>
        <div className="flex max-w-full flex-wrap items-center gap-2">
          <span
            className={cx(
              "inline-flex max-w-full items-center break-words rounded-lg px-3 py-1.5 text-xs font-semibold leading-none shadow-xs border",
              PILL_CLASS[pill.kind],
            )}
          >
            {pill.kind === "checking" ? "● " : ""}
            {pill.text}
            {pill.kind === "checking" ? ` ${connectElapsed}s · ${CONNECT_FLOW_MARKER}` : ""}
            {pill.kind === "ok" ? ` · ${CONNECT_FLOW_MARKER}` : ""}
          </span>
          <Button
            type="button"
            disabled={pill.kind === "checking"}
            onPointerDownCapture={() => {
              skipNextBlurSave.current = true;
            }}
            onMouseDown={() => {
              skipNextBlurSave.current = true;
            }}
            onClick={() => connect(endpoint, model, custom)}
            className="text-xs py-1.5"
          >
            {t("recform.connection.test")}
          </Button>
        </div>
      </div>

      <details className="mt-2 border border-border/40 bg-surface-elevated/40 rounded-xl overflow-hidden group">
        <summary className="flex items-center justify-between p-3 text-sm font-semibold text-text cursor-pointer select-none hover:bg-surface-input/30 transition-colors">
          <span>{t("recform.advanced.toggle")}</span>
          <span className="text-xs text-text-faint transition-transform group-open:rotate-180">▼</span>
        </summary>

        <div className="p-4 border-t border-border/30 flex flex-col gap-4">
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

          <FormRow label={t("recform.experience")} htmlFor="rec-experience">
            <div className="w-96 max-[520px]:w-full">
              <Select
                id="rec-experience"
                aria-label={t("recform.experience")}
                value={
                  settings.path_preference === "realtime"
                    ? "realtime"
                    : settings.path_preference === "sse"
                      ? "sse"
                      : "batch"
                }
                onValueChange={(next) => void onPathPreference(next as "batch" | "sse" | "realtime")}
              >
                <SelectItem value="batch">{t("recform.experience.batch")}</SelectItem>
                <SelectItem value="sse">{t("recform.experience.sse")}</SelectItem>
                <SelectItem value="realtime">{t("recform.experience.realtime")}</SelectItem>
              </Select>
            </div>
          </FormRow>

          <div className="flex flex-col gap-1">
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
          </div>
        </div>
      </details>

      <p className="m-0 text-[10px] text-text-faint mt-1">
        {t("recform.credential.hint", { store: settings.credential_store_label })}
      </p>

      {result && warnings.length > 0 && (
        <ul className="m-0 list-disc pl-5 text-xs text-text-muted">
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
