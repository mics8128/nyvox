import { invoke } from "@tauri-apps/api/core";
import type {
  ConnectionTestResult,
  ConnectRecognitionResult,
  DiscoverModelsResult,
  HotkeyValidation,
  RealtimeStreamingTestResult,
  UiDiagnostics,
  UiSettings,
} from "./types";

export function getSettings(): Promise<UiSettings> {
  return invoke<UiSettings>("get_voice_input_settings");
}

export function getDiagnostics(): Promise<UiDiagnostics> {
  return invoke<UiDiagnostics>("get_voice_input_diagnostics");
}

export function markOnboardingComplete(): Promise<UiSettings> {
  return invoke<UiSettings>("mark_onboarding_complete");
}

export function markOnboardingDismissed(): Promise<UiSettings> {
  return invoke<UiSettings>("mark_onboarding_dismissed");
}

// Re-opens the onboarding wizard; preserves existing settings/credentials.
export function restartOnboarding(): Promise<UiSettings> {
  return invoke<UiSettings>("restart_onboarding");
}

export type PermissionKind = "accessibility" | "input-monitoring" | "microphone";

// Fires the macOS permission prompt (accessibility/input-monitoring also register
// the app into the list) and opens the matching System Settings pane.
export function requestPermission(kind: PermissionKind): Promise<void> {
  return invoke("request_permission", { kind });
}

// True when Accessibility is granted but stale for the running process.
export function accessibilityNeedsRelaunch(): Promise<boolean> {
  return invoke<boolean>("accessibility_needs_relaunch");
}

export function restartApp(): Promise<void> {
  return invoke("restart_app");
}

export function saveRecognitionSettings(
  endpointBaseUrl: string,
  model: string,
  customEndpoint?: boolean,
): Promise<UiSettings> {
  return invoke<UiSettings>("save_recognition_settings", {
    endpointBaseUrl,
    model,
    customEndpoint,
  });
}

// Persist the experience path preference ("robust" | "realtime"). Only acted on
// by the runtime when the profile proves more than one path.
export function savePathPreference(
  preference: "robust" | "realtime",
): Promise<UiSettings> {
  return invoke<UiSettings>("save_path_preference", { preference });
}

// Persist the batch-fallback model used when the primary model is realtime-only.
export function saveFallbackModel(model: string): Promise<UiSettings> {
  return invoke<UiSettings>("save_fallback_model", { model });
}

export function saveActivationMode(mode: "push-to-talk" | "toggle"): Promise<UiSettings> {
  return invoke<UiSettings>("save_activation_mode", { mode });
}

// Persist the UI display locale ("system" or a supported tag like "en"/"ja").
export function saveLocale(locale: string): Promise<UiSettings> {
  return invoke<UiSettings>("save_locale", { locale });
}

// Persist the appearance theme preference ("system" | "light" | "dark"). A
// non-secret UI preference stored in settings.json; the backend broadcasts
// `theme-changed` to all windows after a successful save.
export function saveTheme(theme: "system" | "light" | "dark"): Promise<UiSettings> {
  return invoke<UiSettings>("save_theme", { theme });
}

export function saveRecognitionPrompt(prompt: string): Promise<UiSettings> {
  return invoke<UiSettings>("save_recognition_prompt", { prompt });
}

// Persist the faithful output script normalization direction.
export function saveOutputScript(
  value: "off" | "traditional" | "simplified",
): Promise<UiSettings> {
  return invoke<UiSettings>("save_output_script", { value });
}

// Persist whether to insert spaces between CJK and half-width content.
export function saveAutoSpacing(enabled: boolean): Promise<UiSettings> {
  return invoke<UiSettings>("save_auto_spacing", { enabled });
}

// Persist the punctuation width normalization ("off" | "full-width").
export function savePunctuationWidth(
  value: "off" | "full-width",
): Promise<UiSettings> {
  return invoke<UiSettings>("save_punctuation_width", { value });
}

// Persist the opt-in active-window-title sharing setting.
export function saveShareActiveWindowTitle(enabled: boolean): Promise<UiSettings> {
  return invoke<UiSettings>("save_share_active_window_title", { enabled });
}

export function setDeveloperMode(enabled: boolean): Promise<UiSettings> {
  return invoke<UiSettings>("set_developer_mode", { enabled });
}

export function setLaunchAtLogin(enabled: boolean): Promise<UiSettings> {
  return invoke<UiSettings>("set_launch_at_login", { enabled });
}

export function setListeningPaused(paused: boolean): Promise<UiSettings> {
  return invoke<UiSettings>("set_listening_paused", { paused });
}

export function openSettingsWindow(): Promise<void> {
  return invoke("open_settings_window");
}

export function saveHotkeyBinding(binding: string): Promise<UiSettings> {
  return invoke<UiSettings>("save_hotkey_binding", { binding });
}

export function resetHotkeyBinding(): Promise<UiSettings> {
  return invoke<UiSettings>("reset_hotkey_binding");
}

// Validate a captured candidate (reserved/unsupported rules live in Rust) without
// registering or saving it, so the UI can show the reason the instant capture ends.
export function validateHotkeyBinding(binding: string): Promise<HotkeyValidation> {
  return invoke<HotkeyValidation>("validate_hotkey_binding", { binding });
}

export function startHotkeyCapture(): Promise<void> {
  return invoke<void>("start_hotkey_capture");
}

export function cancelHotkeyCapture(): Promise<boolean> {
  return invoke<boolean>("cancel_hotkey_capture");
}

// Returns whether a credential is present afterwards. The key is stored in the
// Keychain by the backend and never read back into JS.
export function saveApiKey(apiKey: string): Promise<boolean> {
  return invoke<boolean>("save_api_key", { apiKey });
}

export function deleteApiKey(): Promise<void> {
  return invoke("delete_api_key");
}

// One call that doubles as the API-key auth check, reachability check, and
// model discovery via GET /v1/models. Operates on the saved settings, so persist
// the key/endpoint first.
export function discoverModels(): Promise<DiscoverModelsResult> {
  return invoke<DiscoverModelsResult>("discover_models");
}

// Resolve the saved endpoint/model's capability (catalog lookup for known ids
// with zero probe; behavioral probe for unknown ids) and persist the profile.
// Returns a plain-language result. Reflects persisted settings, so save first.
export function resolveRecognitionConnection(): Promise<ConnectionTestResult> {
  return invoke<ConnectionTestResult>("resolve_recognition_connection");
}

// Consolidated connect flow: persists the key (when given) + endpoint/model,
// discovers models (OpenAI path), then resolves capability — in one awaited
// call. Replaces the UI-side save → discover → resolve cascade. The API key is
// stored by the backend and never read back into JS.
export function connectRecognition(args: {
  endpointBaseUrl: string;
  model: string;
  customEndpoint?: boolean;
  apiKey?: string;
}): Promise<ConnectRecognitionResult> {
  return invoke<ConnectRecognitionResult>("connect_recognition", {
    endpointBaseUrl: args.endpointBaseUrl,
    model: args.model,
    customEndpoint: args.customEndpoint,
    apiKey: args.apiKey,
  });
}

export function testRealtimeStreaming(): Promise<RealtimeStreamingTestResult> {
  return invoke<RealtimeStreamingTestResult>("test_realtime_streaming");
}

export function cancelActiveSession(): Promise<void> {
  return invoke("cancel_active_session");
}

export function retryInsertion(text: string): Promise<void> {
  return invoke("retry_insertion", { text });
}

export function dismissHud(): Promise<void> {
  return invoke("dismiss_hud");
}

export function showHud(): Promise<void> {
  return invoke("show_hud");
}

export function hideHud(): Promise<void> {
  return invoke("hide_hud");
}
