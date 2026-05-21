import { en, type MessageKey } from "../i18n/en";
import type { Translate } from "../i18n";

// Stable codes the backend can return as the `String` of a `Result<_, String>`
// command error, or in the `error_code` field of a result struct. Each maps to an
// `error.<code>` catalog key; unknown codes fall back to a generic message so the
// UI never surfaces a raw, untranslated backend string.
const KNOWN_ERROR_KEYS = new Set<string>(
  Object.keys(en).filter((key) => key.startsWith("error.")),
);

// Plain-language result/status codes the backend returns in `message` fields of
// result structs (connection/model-discovery/realtime). These are not errors, so
// they map to `connection.*` / `session.*` keys rather than `error.*`.
const RESULT_MESSAGE_KEYS: Record<string, MessageKey> = {
  "connection-success-realtime-only": "connection.success.realtimeOnly",
  "connection-success-both": "connection.success.both",
  "connection-success-sse": "connection.success.sse",
  "connection-success-batch": "connection.success.batch",
  "connection-success": "connection.success.generic",
  "connection-models-loaded": "connection.models.loaded",
  "realtime-verified": "connection.realtime.verified",
  "session-inserted": "session.inserted",
  "session-copied": "session.copied",
  "session-rerecognizing": "session.rerecognizing",
};

// Resolve a stable backend code to localized, user-facing wording. `code` may be
// a kebab-case command error, a `StableErrorCode` debug name (e.g.
// "ProviderAuthFailed"), or a prefixed code like "unsupported-locale:zh-XX".
export function errorMessage(code: string, t: Translate): string {
  const base = code.includes(":") ? code.slice(0, code.indexOf(":")) : code;
  const key = `error.${base}`;
  if (KNOWN_ERROR_KEYS.has(key)) {
    return t(key as MessageKey);
  }
  return t("error.unknown");
}

// Convenience for catch blocks that hold an `unknown`: extract the backend code
// string (Tauri rejects with the `Err` String) and localize it.
export function errorMessageFrom(error: unknown, t: Translate): string {
  const code = error instanceof Error ? error.message : String(error);
  return errorMessage(code, t);
}

// Resolve a backend result `message` code (success or failure) to localized text.
// Success codes map to `connection.*`; everything else routes through the error
// map (so failure result codes localize too), ultimately falling back to a
// generic message.
export function resultMessage(code: string, t: Translate): string {
  const mapped = RESULT_MESSAGE_KEYS[code];
  if (mapped) return t(mapped);
  return errorMessage(code, t);
}
