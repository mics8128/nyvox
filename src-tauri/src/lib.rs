use nyvox_core::diagnostics::{
    build_diagnostics_snapshot, sanitize_endpoint_host, NetworkDiagnostics, ProviderCapability,
};
use nyvox_core::session::ReadinessReport;
use nyvox_core::settings::{
    load_api_key_with_env_override, CredentialSource, KeychainUnavailableStore, VoiceInputSettings,
};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
struct UiSettings {
    activation_mode: &'static str,
    hotkey: String,
    endpoint_base_url: String,
    endpoint_host: String,
    model: String,
    language_profile: &'static str,
    partial_transcripts: bool,
    output_mode: &'static str,
    onboarding_complete: bool,
    remote_disclosure_acknowledged: bool,
    raw_audio_retention: &'static str,
}

#[derive(Clone, Debug, Serialize)]
struct UiDiagnostics {
    microphone_ready: bool,
    accessibility_ready: bool,
    input_monitoring_ready: bool,
    endpoint_host: String,
    credential_present: bool,
    credential_source: &'static str,
    provider_capability: &'static str,
    selected_upload_encoder: &'static str,
    network_reachable: bool,
    last_session_status: &'static str,
    privacy_safe: bool,
}

#[derive(Clone, Debug, Serialize)]
struct UiSessionEvent {
    sequence: u64,
    kind: &'static str,
    text: Option<String>,
    dropped_audio_level_events: u64,
}

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Nyvox Tauri v2 shell ready for {name}")
}

#[tauri::command]
fn get_voice_input_settings() -> UiSettings {
    let settings = VoiceInputSettings::default();
    UiSettings {
        activation_mode: "push-to-talk",
        hotkey: settings.hotkey,
        endpoint_host: sanitize_endpoint_host(&settings.endpoint_base_url),
        endpoint_base_url: settings.endpoint_base_url,
        model: settings.model,
        language_profile: "Traditional Chinese + English",
        partial_transcripts: settings.partial_transcripts,
        output_mode: "auto-insert",
        onboarding_complete: settings.onboarding_complete,
        remote_disclosure_acknowledged: settings.remote_disclosure_acknowledged,
        raw_audio_retention: "off",
    }
}

#[tauri::command]
fn get_voice_input_diagnostics() -> UiDiagnostics {
    let settings = VoiceInputSettings::default();
    let credential = load_api_key_with_env_override(&KeychainUnavailableStore)
        .ok()
        .flatten();
    let network = NetworkDiagnostics::reachable(
        &settings.endpoint_base_url,
        std::time::SystemTime::UNIX_EPOCH,
    );
    let snapshot = build_diagnostics_snapshot(
        &ReadinessReport::ready(),
        &settings,
        credential.as_ref(),
        ProviderCapability::BatchSse,
        None,
        None,
        network,
    );

    UiDiagnostics {
        microphone_ready: snapshot.permissions.microphone_ready,
        accessibility_ready: snapshot.permissions.accessibility_ready,
        input_monitoring_ready: snapshot.permissions.input_monitoring_ready,
        endpoint_host: snapshot.provider.sanitized_host.clone(),
        credential_present: snapshot.provider.credential_present,
        credential_source: match credential.map(|credential| credential.source) {
            Some(CredentialSource::Environment) => "environment",
            Some(CredentialSource::Keychain) => "keychain",
            None => "missing",
        },
        provider_capability: "batch+sse",
        selected_upload_encoder: "wav-pcm16",
        network_reachable: snapshot.network.reachable,
        last_session_status: "none",
        privacy_safe: snapshot.assert_privacy_safe().is_ok(),
    }
}

#[tauri::command]
fn get_mock_session_events() -> Vec<UiSessionEvent> {
    vec![
        UiSessionEvent {
            sequence: 1,
            kind: "recording",
            text: None,
            dropped_audio_level_events: 0,
        },
        UiSessionEvent {
            sequence: 2,
            kind: "audio-level",
            text: None,
            dropped_audio_level_events: 0,
        },
        UiSessionEvent {
            sequence: 3,
            kind: "recognizing",
            text: None,
            dropped_audio_level_events: 0,
        },
        UiSessionEvent {
            sequence: 4,
            kind: "partial-transcript",
            text: Some("正在辨識 partial transcript".to_owned()),
            dropped_audio_level_events: 0,
        },
        UiSessionEvent {
            sequence: 5,
            kind: "success",
            text: Some("完成並準備插入".to_owned()),
            dropped_audio_level_events: 0,
        },
    ]
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_keyring::init())
        .invoke_handler(tauri::generate_handler![
            greet,
            get_voice_input_settings,
            get_voice_input_diagnostics,
            get_mock_session_events
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
