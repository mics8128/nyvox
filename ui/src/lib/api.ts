import { invoke } from "@tauri-apps/api/core";
import type { ConnectionTestResult, UiDiagnostics, UiSettings } from "./types";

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

export function saveRecognitionSettings(
  endpointBaseUrl: string,
  model: string,
): Promise<UiSettings> {
  return invoke<UiSettings>("save_recognition_settings", {
    endpointBaseUrl,
    model,
  });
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
