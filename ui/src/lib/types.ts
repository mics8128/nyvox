// Shapes mirror the Rust `UiSettings` / `UiDiagnostics` structs in src-tauri/src/lib.rs.

// Mirror of the persisted endpoint profile: supported paths, the working
// realtime session shape, batch-fallback availability, and freshness.
export type UiEndpointProfile = {
  fresh: boolean;
  resolved: boolean;
  batch_supported: boolean;
  sse_supported: boolean;
  realtime_supported: boolean;
  realtime_shape: string; // "none" | "continuous" | "server-vad"
  has_batch_fallback: boolean;
  // True only when >1 path is proven (path-preference control is shown).
  offers_path_choice: boolean;
  // True when the primary model is realtime-only (fallback-model control shown).
  realtime_only: boolean;
  capability_label: string;
};

// Result of validating a captured hotkey candidate (mirror Rust HotkeyValidation).
export type HotkeyValidation = {
  ok: boolean;
  normalized: string | null;
  label: string | null;
  error: string | null;
};

export type UiSettings = {
  activation_mode: string;
  // UI display locale: "system" (follow OS) or a supported tag.
  locale: string;
  // Appearance theme preference: "system" (follow OS), "light", or "dark".
  theme: string;
  hotkey: string;
  hotkey_binding: string;
  hotkey_binding_label: string;
  hotkey_label_style: string;
  hotkey_backend_preference: string;
  hotkey_capture_strategy: string;
  endpoint_base_url: string;
  endpoint_host: string;
  // Primary recognition model.
  model: string;
  // Batch-fallback model used when the primary model has no batch path.
  fallback_model: string;
  // OpenAI(default) vs custom-endpoint toggle.
  custom_endpoint: boolean;
  // Experience path preference ("robust" | "realtime").
  path_preference: string;
  platform: string;
  credential_store_label: string;
  language_profile: string;
  partial_transcripts: boolean;
  output_mode: string;
  // Faithful output script normalization: "off" | "traditional" | "simplified".
  output_script: string;
  // Insert spaces between CJK and adjacent half-width content.
  auto_spacing: boolean;
  // Punctuation width normalization: "off" | "full-width".
  punctuation_width: string;
  // Opt-in: send the active foreground window title to the provider as context.
  share_active_window_title: boolean;
  launch_at_login: boolean;
  listening_paused: boolean;
  desktop_integration_available: boolean;
  onboarding_complete: boolean;
  remote_disclosure_acknowledged: boolean;
  raw_audio_retention: string;
  prompt: string;
  developer_mode: boolean;
  // Resolved endpoint profile for the current endpoint/model.
  profile: UiEndpointProfile;
};

export type UiDiagnostics = {
  microphone_ready: boolean;
  accessibility_ready: boolean;
  input_monitoring_ready: boolean;
  endpoint_host: string;
  credential_present: boolean;
  credential_source: string;
  provider_capability: string;
  // True when the profile is stale (config changed since it was measured).
  profile_stale: boolean;
  profile: UiEndpointProfile;
  path_preference: string;
  optimized_streaming_status: string;
  realtime_endpoint_host: string;
  model: string;
  fallback_model: string;
  selected_upload_encoder: string;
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
  menu_bar_available: boolean;
  launch_at_login_enabled: boolean;
  launch_at_login_remediation: string;
  listening_paused: boolean;
  desktop_integration_available: boolean;
  native_insertion_diagnostics_available: boolean;
  insertion_path_diagnostics_available: boolean;
  insertion_path: string;
  insertion_status: string;
  insertion_error_code: string | null;
  insertion_clipboard_snapshots_saved: number;
  insertion_clipboard_restores_completed: number;
  local_session_events: UiLocalSessionDiagnosticEvent[];
};

// Bounded active application context + title-context prompt delivery for a
// session. Developer-mode only; L1/L2 metadata + delivery decision, never page
// contents, selected text, document body, clipboard, audio, or transcript body.
export type UiActiveContextDiagnostics = {
  platform: string;
  app_name: string | null;
  app_identity: string | null;
  pid: number | null;
  window_title: string | null;
  focused_role: string | null;
  focused_subrole: string | null;
  capture_status: string;
  fallback_reason: string | null;
  target_is_nyvox: boolean;
  recognition_path: string;
  realtime_shape: string | null;
  model: string;
  context_prompt_supported: boolean;
  context_prompt_sent: boolean;
  context_prompt_text: string | null;
  context_omission_reason: string | null;
};

export type UiLocalSessionDiagnosticEvent = {
  sequence: number;
  kind: string;
  hud_state: string;
  text_present: boolean;
  // Recognized/inserted text — present only in developer mode (dev-only, never persisted).
  text: string | null;
  error_code: string | null;
  message: string | null;
  endpoint_host: string | null;
  dropped_audio_level_events: number;
  // Dev-only bounded active context + prompt delivery for the session.
  active_context: UiActiveContextDiagnostics | null;
};

// A model offered for selection: a discovered id annotated with catalog metadata
// (in_catalog=false entries remain selectable plain entries).
export type ModelChoice = {
  id: string;
  in_catalog: boolean;
  recommended: boolean;
  speed_hint: string;
  streaming_hint: string;
  batch_supported: boolean;
  sse_supported: boolean;
  realtime_supported: boolean;
  realtime_only: boolean;
};

// Result of discover_models (auth + reachability + model list in one call).
export type DiscoverModelsResult = {
  ok: boolean;
  error_code: string | null;
  message: string;
  // True when /v1/models was unavailable → fall back to free-text entry.
  discovery_unavailable: boolean;
  models: ModelChoice[];
  default_model: string | null;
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

// Result of resolving the configured recognition endpoint (mirror Rust
// ConnectionTestResult). `classification` is a plain capability label.
export type ConnectionTestResult = {
  ok: boolean;
  classification: string | null;
  error_code: string | null;
  message: string;
  warnings: string[];
  // True when resolved from the catalog with zero probe.
  from_catalog: boolean;
};

// One-shot result of the consolidated connect flow (mirror Rust
// ConnectRecognitionResult): updated settings, discovered models, and the
// capability resolution — returned by a single `connect_recognition` call.
export type ConnectRecognitionResult = {
  settings: UiSettings;
  models: ModelChoice[];
  discovery_unavailable: boolean;
  connection: ConnectionTestResult;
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
