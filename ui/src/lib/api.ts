import { invoke } from "@tauri-apps/api/core";
import type {
  ConnectionTestResult,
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
): Promise<UiSettings> {
  return invoke<UiSettings>("save_recognition_settings", {
    endpointBaseUrl,
    model,
  });
}

export function saveHotkeyBinding(binding: string): Promise<UiSettings> {
  return invoke<UiSettings>("save_hotkey_binding", { binding });
}

export function resetHotkeyBinding(): Promise<UiSettings> {
  return invoke<UiSettings>("reset_hotkey_binding");
}

export function captureHotkeyBinding(): Promise<string> {
  return invoke<string>("capture_hotkey_binding");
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

// Probes the saved endpoint/model/key. Reflects persisted settings, so save first.
export function testRecognitionConnection(): Promise<ConnectionTestResult> {
  return invoke<ConnectionTestResult>("test_recognition_connection");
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
