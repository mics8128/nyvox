// Shapes mirror the Rust `UiSettings` / `UiDiagnostics` structs in src-tauri/src/lib.rs.

export type UiSettings = {
  activation_mode: string;
  hotkey: string;
  hotkey_binding: string;
  hotkey_binding_label: string;
  hotkey_backend_preference: string;
  endpoint_base_url: string;
  endpoint_host: string;
  model: string;
  platform: string;
  credential_store_label: string;
  language_profile: string;
  partial_transcripts: boolean;
  output_mode: string;
  onboarding_complete: boolean;
  remote_disclosure_acknowledged: boolean;
  raw_audio_retention: string;
};

export type UiDiagnostics = {
  microphone_ready: boolean;
  accessibility_ready: boolean;
  input_monitoring_ready: boolean;
  endpoint_host: string;
  credential_present: boolean;
  credential_source: string;
  provider_capability: string;
  optimized_streaming_status: string;
  realtime_endpoint_host: string;
  realtime_model: string;
  selected_upload_encoder: string;
  network_reachable: boolean;
  last_session_status: string;
  privacy_safe: boolean;
  platform: string;
  credential_store_label: string;
  accessibility_label: string;
  input_monitoring_label: string;
  windows_native_insertion_available: boolean;
  windows_native_insertion_backend: string;
  windows_native_insertion_remediation: string;
  windows_native_insertion_clipboard_free_auto_insert: boolean;
  hotkey_backend: string;
  hotkey_configured_binding: string;
  hotkey_binding: string;
  hotkey_registered: boolean;
  hotkey_fallback_active: boolean;
  hotkey_remediation: string;
};

// HUD lifecycle states derived from core session events. `failed-with-text`
// keeps the recovery surface open; `empty` is a non-error no-output outcome.
export type HudState =
  | "idle"
  | "recording"
  | "tail-finalizing"
  | "recognizing"
  | "inserting"
  | "success"
  | "cancelled"
  | "empty"
  | "failed-with-text";

// Payload broadcast to the HUD window as `session-event`. Mirrors the relevant
// fields of core `SessionEvent` plus a derived `hud_state` the Rust dispatcher sets.
export type SessionEventPayload = {
  sequence: number;
  kind: string;
  hud_state: HudState;
  text?: string | null;
  normalized_level?: number | null;
  error_code?: string | null;
  message?: string | null;
  endpoint_host?: string | null;
  dropped_audio_level_events?: number;
};

// Loadable wraps async data so the UI can show real loading / error states
// instead of optimistic "everything ready" placeholders.
export type Loadable<T> =
  | { status: "loading" }
  | { status: "error"; message: string }
  | { status: "ready"; value: T };

// Result of probing the configured recognition endpoint (mirror Rust ConnectionTestResult).
export type ConnectionTestResult = {
  ok: boolean;
  classification: string | null;
  error_code: string | null;
  message: string;
  warnings: string[];
};

export type RealtimeStreamingTestResult = {
  ok: boolean;
  status: string;
  endpoint_host: string;
  realtime_endpoint_host: string;
  model: string;
  realtime_model: string;
  event_counts: {
    ready: number;
    committed: number;
    delta: number;
    completed: number;
  };
  item_correlation: boolean;
  first_delta_ms: number | null;
  final_ms: number | null;
  budget_misses: string[];
  error_code: string | null;
  message: string;
};
