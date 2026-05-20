mod capture;
mod hotkey;
mod platform;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nyvox_core::diagnostics::{
    build_diagnostics_snapshot, NetworkDiagnostics, OptimizedQueueDiagnostics,
    OptimizedRealtimeEventCounts, OptimizedVoiceInputDiagnostics, OptimizedVoiceInputStatus,
    ProviderCapability,
};
use nyvox_core::engine::{
    RealtimeAudioFrame, RealtimeRecognitionEngine, RealtimeRecognitionOptions,
    RealtimeTranscriptEvent, RealtimeTranscriptionSession,
};
use nyvox_core::insertion::InsertionStatus;
use nyvox_core::settings::{
    ApiKeyCredential, ApiKeyStore, CredentialSource, PersistentSettingsStore, VoiceInputSettings,
};
use nyvox_core::types::{RecognitionOptions, StableErrorCode};
use nyvox_engine_openai::{
    OpenAiCompatibleConfig, OpenAiCompatibleEngine, ProviderCapabilityClassification,
    ProviderCapabilityReport,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, Size, WindowEvent};
use tauri_plugin_global_shortcut::GlobalShortcutExt;
use tauri_plugin_keyring::KeyringExt;

const HUD_LABEL: &str = "hud";
const MAIN_LABEL: &str = "main";
const HUD_HIDE_DELAY_MS: u64 = 600;
const HUD_SUCCESS_HIDE_DELAY_MS: u64 = 1800;
const HUD_BOTTOM_MARGIN: f64 = 120.0;
const HUD_WIDTH: f64 = 280.0;
const HUD_DEFAULT_HEIGHT: f64 = 72.0;
const HUD_RECOVERY_HEIGHT: f64 = 154.0;

const KEYRING_SERVICE: &str = "dev.nyvox.app";
const KEYRING_USER: &str = "openai-api-key";
const REALTIME_WARM_IDLE_TIMEOUT: Duration = Duration::from_secs(45);

// ---------------------------------------------------------------------------
// UI DTOs (mirror ui/src/lib/types.ts)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize)]
struct UiSettings {
    activation_mode: &'static str,
    hotkey: String,
    hotkey_binding: String,
    hotkey_binding_label: String,
    hotkey_backend_preference: &'static str,
    endpoint_base_url: String,
    endpoint_host: String,
    model: String,
    platform: &'static str,
    credential_store_label: &'static str,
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
    optimized_streaming_status: &'static str,
    realtime_endpoint_host: String,
    realtime_model: String,
    selected_upload_encoder: &'static str,
    network_reachable: bool,
    last_session_status: &'static str,
    privacy_safe: bool,
    platform: &'static str,
    credential_store_label: &'static str,
    accessibility_label: &'static str,
    input_monitoring_label: &'static str,
    windows_native_insertion_available: bool,
    windows_native_insertion_backend: &'static str,
    windows_native_insertion_remediation: &'static str,
    windows_native_insertion_clipboard_free_auto_insert: bool,
    hotkey_backend: &'static str,
    hotkey_configured_binding: String,
    hotkey_binding: String,
    hotkey_registered: bool,
    hotkey_fallback_active: bool,
    hotkey_remediation: &'static str,
}

#[derive(Clone, Debug, Serialize)]
struct HotkeyCaptureResult {
    ok: bool,
    binding: Option<String>,
    error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
struct ConnectionTestResult {
    ok: bool,
    classification: Option<String>,
    error_code: Option<String>,
    message: String,
    warnings: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
struct RealtimeStreamingTestResult {
    ok: bool,
    status: String,
    endpoint_host: String,
    realtime_endpoint_host: String,
    model: String,
    realtime_model: String,
    event_counts: RealtimeSmokeEventCounts,
    item_correlation: bool,
    first_delta_ms: Option<u128>,
    final_ms: Option<u128>,
    budget_misses: Vec<String>,
    error_code: Option<String>,
    message: String,
}

#[derive(Clone, Debug, Default, Serialize)]
struct RealtimeSmokeEventCounts {
    ready: u32,
    committed: u32,
    delta: u32,
    completed: u32,
}

impl ConnectionTestResult {
    fn failure(code: StableErrorCode) -> Self {
        Self {
            ok: false,
            classification: None,
            error_code: Some(format!("{code:?}")),
            message: connection_message(code).to_owned(),
            warnings: Vec::new(),
        }
    }

    fn from_report(report: ProviderCapabilityReport) -> Self {
        if let Some(code) = report.error {
            return Self {
                warnings: report.warnings,
                ..Self::failure(code)
            };
        }
        let classification = report
            .classification
            .map(classification_label)
            .map(str::to_owned)
            .or_else(|| {
                Some(
                    if report.sse_supported {
                        "batch+sse"
                    } else {
                        "batch-only"
                    }
                    .to_owned(),
                )
            });
        Self {
            ok: true,
            classification,
            error_code: None,
            message: "連線成功，設定可用。".to_owned(),
            warnings: report.warnings,
        }
    }
}

fn classification_label(c: ProviderCapabilityClassification) -> &'static str {
    match c {
        ProviderCapabilityClassification::BatchOnly => "batch-only",
        ProviderCapabilityClassification::BatchSse => "batch+sse",
        ProviderCapabilityClassification::Realtime => "realtime",
    }
}

pub(crate) fn connection_message(code: StableErrorCode) -> &'static str {
    use StableErrorCode::*;
    match code {
        ConfigurationMissing => "設定不完整：請確認 endpoint 與 model 已填寫。",
        CredentialMissing => "找不到 API key：請先在設定填入並儲存。",
        ProviderAuthFailed => "驗證失敗：API key 不正確或無權限。",
        ProviderRateLimited => "被限流（rate limited）：請稍後再試。",
        ProviderQuotaExhausted => "額度用盡：請檢查帳戶用量。",
        ProviderIncompatible => "endpoint 回應與預期不符，請確認 endpoint 與 model。",
        RealtimeUnavailable => "此 endpoint/model 尚未通過 realtime append/commit 驗證。",
        RealtimeBackpressure => "realtime 音訊佇列過載，已保留本機音訊。",
        RealtimeProtocolError => "realtime 協定事件不完整或順序不符。",
        RecognitionTimeout => "逾時：請檢查網路或 endpoint。",
        NetworkUnreachable => "無法連線：請檢查網路或 endpoint URL。",
        StreamingFailed => "辨識串流失敗，請重試或在設定關閉 partial transcripts。",
        EncoderFailure => "音訊編碼失敗（內部錯誤）。",
        UnsupportedAudioFormat => "endpoint 不接受此音訊格式。",
        PermissionMicrophoneMissing => "沒有麥克風權限：請到系統設定開啟。",
        PermissionAccessibilityMissing => {
            "沒有輔助功能權限：請至系統設定開啟「輔助功能」以支援自動貼上。"
        }
        PermissionInputMonitoringMissing => "沒有輸入監控權限：請至系統設定開啟「輸入監控」。",
        HotkeyPermissionMissing => "沒有熱鍵權限：請到系統設定開啟相關權限。",
        PlatformNotSupportedYet => "此平台暫不支援該功能。",
        CredentialStorageUnavailable => "金鑰儲存空間不可用，無法儲存 API key。",
        DeviceUnavailable => "找不到可用的麥克風裝置。",
        InsertionTargetMissing => "找不到可寫入的文字目標；請把游標放在文字欄位後再試。",
        InsertionTargetLost => "Windows 文字輸入目標暫時不可用或已失焦；文字已保留，可重試。",
        SecureInputBlocked => "偵測到安全輸入欄位，文字已保留。",
        _ => "無法完成：請檢查 endpoint、model 與 API key。",
    }
}

/// Payload broadcast to the HUD window as the `session-event` Tauri event.
/// The future capture pipeline produces these via [`dispatch_session_event`];
/// today they are also produced by the DEV HUD fixture and the command seams.
#[derive(Clone, Debug, Serialize)]
pub struct SessionEventPayload {
    pub sequence: u64,
    pub kind: String,
    pub hud_state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normalized_level: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint_host: Option<String>,
    pub dropped_audio_level_events: u64,
}

// ---------------------------------------------------------------------------
// Settings persistence
// ---------------------------------------------------------------------------

fn config_dir(app: &AppHandle) -> PathBuf {
    app.path()
        .app_config_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
}

fn settings_store(app: &AppHandle) -> PersistentSettingsStore {
    PersistentSettingsStore::new(config_dir(app).join("settings.json"))
}

pub(crate) fn load_settings(app: &AppHandle) -> VoiceInputSettings {
    settings_store(app)
        .load()
        .map(|result| result.settings)
        .unwrap_or_default()
}

/// Channel to the capture worker thread, shared with the hotkey handler and the
/// cancel command via managed state.
struct CaptureChannel(Mutex<std::sync::mpsc::Sender<capture::CaptureCommand>>);

impl CaptureChannel {
    fn send(&self, command: capture::CaptureCommand) {
        if let Ok(tx) = self.0.lock() {
            let _ = tx.send(command);
        }
    }

    fn sender(&self) -> Option<std::sync::mpsc::Sender<capture::CaptureCommand>> {
        self.0.lock().ok().map(|tx| tx.clone())
    }
}

#[derive(Default)]
struct HotkeyStatus(Mutex<HotkeyStatusState>);

#[derive(Clone, Debug)]
struct HotkeyStatusState {
    failure: Option<String>,
    diagnostics: hotkey::HotkeyDiagnostics,
}

impl Default for HotkeyStatusState {
    fn default() -> Self {
        Self {
            failure: None,
            diagnostics: hotkey::HotkeyDiagnostics::default(),
        }
    }
}

impl HotkeyStatus {
    fn record_failure(&self, message: String, diagnostics: hotkey::HotkeyDiagnostics) {
        if let Ok(mut state) = self.0.lock() {
            *state = HotkeyStatusState {
                failure: Some(message),
                diagnostics,
            };
        }
    }

    fn record_success(&self, diagnostics: hotkey::HotkeyDiagnostics) {
        if let Ok(mut state) = self.0.lock() {
            *state = HotkeyStatusState {
                failure: None,
                diagnostics,
            };
        }
    }

    fn failed(&self) -> bool {
        self.0
            .lock()
            .map(|state| state.failure.is_some())
            .unwrap_or(false)
    }

    fn diagnostics(&self) -> hotkey::HotkeyDiagnostics {
        self.0
            .lock()
            .map(|state| state.diagnostics.clone())
            .unwrap_or_default()
    }
}

struct RealtimeWarmState {
    inner: Arc<Mutex<Option<WarmedRealtimeSession>>>,
}

impl Default for RealtimeWarmState {
    fn default() -> Self {
        Self {
            inner: Arc::new(Mutex::new(None)),
        }
    }
}

struct WarmedRealtimeSession {
    signature: String,
    expires_at: Instant,
    session: Box<dyn RealtimeTranscriptionSession + Send>,
}

impl RealtimeWarmState {
    fn store(&self, warmed: WarmedRealtimeSession) {
        if let Ok(mut inner) = self.inner.lock() {
            if let Some(mut previous) = inner.take() {
                let _ = previous.session.close();
            }
            *inner = Some(warmed);
        }
    }

    fn take_matching(
        &self,
        signature: &str,
    ) -> Option<Box<dyn RealtimeTranscriptionSession + Send>> {
        let mut inner = self.inner.lock().ok()?;
        let mut warmed = inner.take()?;
        if warmed.signature == signature && warmed.expires_at > Instant::now() {
            Some(warmed.session)
        } else {
            let _ = warmed.session.close();
            None
        }
    }

    fn clear(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            if let Some(mut warmed) = inner.take() {
                let _ = warmed.session.close();
            }
        }
    }

    fn clear_if_expired(&self, signature: &str, expires_at: Instant) {
        if Instant::now() < expires_at {
            return;
        }
        if let Ok(mut inner) = self.inner.lock() {
            let expired_match = inner
                .as_ref()
                .map(|warmed| warmed.signature == signature && warmed.expires_at <= expires_at)
                .unwrap_or(false);
            if expired_match {
                if let Some(mut warmed) = inner.take() {
                    let _ = warmed.session.close();
                }
            }
        }
    }
}

fn realtime_warm_signature(settings: &VoiceInputSettings, credential: &ApiKeyCredential) -> String {
    format!(
        "{}\n{}\n{:?}\n{:?}",
        settings.endpoint_base_url.trim(),
        settings.model.trim(),
        settings.language,
        credential.source
    )
}

fn realtime_warming_enabled(settings: &VoiceInputSettings) -> bool {
    settings.remote_disclosure_acknowledged
}

pub(crate) fn take_warmed_realtime_session(
    app: &AppHandle,
    settings: &VoiceInputSettings,
    credential: &ApiKeyCredential,
) -> Option<Box<dyn RealtimeTranscriptionSession + Send>> {
    if !realtime_warming_enabled(settings) {
        clear_realtime_warm(app);
        return None;
    }
    let signature = realtime_warm_signature(settings, credential);
    app.try_state::<RealtimeWarmState>()
        .and_then(|state| state.take_matching(&signature))
}

fn clear_realtime_warm(app: &AppHandle) {
    if let Some(state) = app.try_state::<RealtimeWarmState>() {
        state.clear();
    }
}

fn window_event_should_clear_realtime_warm(event: &WindowEvent) -> bool {
    #[cfg(any(target_os = "ios", target_os = "android"))]
    {
        matches!(event, WindowEvent::Suspended)
    }
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    {
        let _ = event;
        false
    }
}

/// OS-backed credential store (via tauri-plugin-keyring) implementation of the
/// core `ApiKeyStore`. Used for **release** builds.
struct KeyringApiKeyStore<'a> {
    app: &'a AppHandle,
}

impl ApiKeyStore for KeyringApiKeyStore<'_> {
    fn save_api_key(&self, api_key: &str) -> Result<(), StableErrorCode> {
        map_credential_store_error(self.app.keyring().set_password(
            KEYRING_SERVICE,
            KEYRING_USER,
            api_key,
        ))
    }

    fn load_api_key(&self) -> Result<Option<String>, StableErrorCode> {
        map_credential_store_error(
            self.app
                .keyring()
                .get_password(KEYRING_SERVICE, KEYRING_USER),
        )
    }
}

fn map_credential_store_error<T, E>(result: Result<T, E>) -> Result<T, StableErrorCode> {
    result.map_err(|_| StableErrorCode::CredentialStorageUnavailable)
}

/// Plaintext file `ApiKeyStore` used only in **debug** builds, to avoid
/// OS-backed credential prompts while iterating with unstable dev signatures.
/// Release builds never use this.
struct FileApiKeyStore<'a> {
    app: &'a AppHandle,
}

impl FileApiKeyStore<'_> {
    fn path(&self) -> PathBuf {
        config_dir(self.app).join("dev-api-key")
    }
}

impl ApiKeyStore for FileApiKeyStore<'_> {
    fn save_api_key(&self, api_key: &str) -> Result<(), StableErrorCode> {
        let path = self.path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|_| StableErrorCode::Internal)?;
        }
        std::fs::write(path, api_key).map_err(|_| StableErrorCode::Internal)
    }

    fn load_api_key(&self) -> Result<Option<String>, StableErrorCode> {
        match std::fs::read_to_string(self.path()) {
            Ok(value) => Ok(Some(value).filter(|v| !v.trim().is_empty())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(StableErrorCode::Internal),
        }
    }
}

/// Current credential from the build-appropriate store (debug → plaintext file,
/// release → OS-backed credential store). No environment-variable channel: the
/// product credential comes from the credential store / UI only.
pub(crate) fn current_credential(app: &AppHandle) -> Option<ApiKeyCredential> {
    let loaded = if cfg!(debug_assertions) {
        FileApiKeyStore { app }.load_api_key()
    } else {
        KeyringApiKeyStore { app }.load_api_key()
    };
    loaded.ok().flatten().map(|value| ApiKeyCredential {
        value,
        source: CredentialSource::Keychain,
    })
}

fn store_api_key(app: &AppHandle, api_key: &str) -> Result<(), StableErrorCode> {
    if cfg!(debug_assertions) {
        FileApiKeyStore { app }.save_api_key(api_key)
    } else {
        KeyringApiKeyStore { app }.save_api_key(api_key)
    }
}

fn clear_api_key(app: &AppHandle) {
    if cfg!(debug_assertions) {
        let _ = std::fs::remove_file(FileApiKeyStore { app }.path());
    } else {
        let _ = app.keyring().delete_password(KEYRING_SERVICE, KEYRING_USER);
    }
}

fn language_profile(settings: &VoiceInputSettings) -> &'static str {
    use nyvox_core::types::LanguagePreference::*;
    match settings.language {
        TraditionalChinese => "Traditional Chinese",
        English => "English",
        MixedTraditionalChineseEnglish => "Traditional Chinese + English",
        Auto => "Auto",
    }
}

fn activation_label(settings: &VoiceInputSettings) -> &'static str {
    use nyvox_core::settings::ActivationMode::*;
    match settings.activation_mode {
        PushToTalk => "push-to-talk",
        Toggle => "toggle",
    }
}

fn output_mode_label(settings: &VoiceInputSettings) -> &'static str {
    use nyvox_core::insertion::OutputMode::*;
    match settings.output_mode {
        AutoInsert => "auto-insert",
        ClipboardOnly => "clipboard-only",
        PreviewFirst => "preview-first",
    }
}

fn to_ui_settings(settings: VoiceInputSettings) -> UiSettings {
    UiSettings {
        activation_mode: activation_label(&settings),
        hotkey: settings.hotkey.clone(),
        hotkey_binding: settings.hotkey_binding.normalized.clone(),
        hotkey_binding_label: settings.hotkey_binding.display_label.clone(),
        hotkey_backend_preference: settings.hotkey_binding.backend_label(),
        endpoint_host: nyvox_core::diagnostics::sanitize_endpoint_host(&settings.endpoint_base_url),
        language_profile: language_profile(&settings),
        partial_transcripts: settings.partial_transcripts,
        output_mode: output_mode_label(&settings),
        onboarding_complete: settings.onboarding_complete,
        remote_disclosure_acknowledged: settings.remote_disclosure_acknowledged,
        raw_audio_retention: "off",
        endpoint_base_url: settings.endpoint_base_url,
        model: settings.model,
        platform: platform::platform_label(),
        credential_store_label: platform::credential_store_label(),
    }
}

// ---------------------------------------------------------------------------
// Settings-window commands
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_voice_input_settings(app: AppHandle) -> UiSettings {
    to_ui_settings(load_settings(&app))
}

#[tauri::command]
fn get_voice_input_diagnostics(app: AppHandle) -> UiDiagnostics {
    let settings = load_settings(&app);
    let credential = current_credential(&app);
    let network = NetworkDiagnostics::reachable(
        &settings.endpoint_base_url,
        std::time::SystemTime::UNIX_EPOCH,
    );
    let mut readiness = platform::check_readiness();
    if app
        .try_state::<HotkeyStatus>()
        .map(|state| state.failed())
        .unwrap_or(false)
    {
        readiness.input_monitoring_permission = Err(StableErrorCode::HotkeyPermissionMissing);
    }
    let snapshot = build_diagnostics_snapshot(
        &readiness,
        &settings,
        credential.as_ref(),
        ProviderCapability::BatchSse,
        None,
        None,
        network,
    );
    let native_insertion = platform::windows_native_insertion_diagnostics();
    let hotkey_diagnostics = app
        .try_state::<HotkeyStatus>()
        .map(|status| status.diagnostics())
        .unwrap_or_default();

    UiDiagnostics {
        microphone_ready: snapshot.permissions.microphone_ready,
        accessibility_ready: snapshot.permissions.accessibility_ready,
        input_monitoring_ready: snapshot.permissions.input_monitoring_ready,
        endpoint_host: snapshot.provider.sanitized_host.clone(),
        credential_present: snapshot.provider.credential_present,
        credential_source: match credential.map(|credential| credential.source) {
            Some(CredentialSource::Environment) => "environment",
            Some(CredentialSource::Keychain) => {
                platform::credential_source_label(cfg!(debug_assertions))
            }
            None => "missing",
        },
        provider_capability: "batch+sse",
        optimized_streaming_status: if !snapshot.provider.credential_present
            || settings.endpoint_base_url.trim().is_empty()
            || settings.model.trim().is_empty()
        {
            "blocked"
        } else {
            "not_tested"
        },
        realtime_endpoint_host: OpenAiCompatibleConfig {
            base_url: settings.endpoint_base_url.clone(),
            ..OpenAiCompatibleConfig::default()
        }
        .realtime_url()
        .map(|url| nyvox_core::diagnostics::sanitize_endpoint_host(&url))
        .unwrap_or_default(),
        realtime_model: settings.model.clone(),
        selected_upload_encoder: "wav-pcm16",
        network_reachable: snapshot.network.reachable,
        last_session_status: "none",
        privacy_safe: snapshot.assert_privacy_safe().is_ok(),
        platform: platform::platform_label(),
        credential_store_label: platform::credential_store_label(),
        accessibility_label: platform::diagnostics_labels().0,
        input_monitoring_label: platform::diagnostics_labels().1,
        windows_native_insertion_available: native_insertion.available,
        windows_native_insertion_backend: native_insertion.backend,
        windows_native_insertion_remediation: native_insertion.remediation,
        windows_native_insertion_clipboard_free_auto_insert: native_insertion
            .clipboard_free_auto_insert,
        hotkey_backend: hotkey_diagnostics.backend.as_str(),
        hotkey_configured_binding: hotkey_diagnostics.configured_binding,
        hotkey_binding: hotkey_diagnostics.active_binding,
        hotkey_registered: hotkey_diagnostics.registered,
        hotkey_fallback_active: hotkey_diagnostics.fallback_active,
        hotkey_remediation: hotkey_diagnostics.remediation,
    }
}

#[tauri::command]
fn mark_onboarding_complete(app: AppHandle) -> Result<UiSettings, String> {
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    settings.onboarding_complete = true;
    settings.onboarding_dismissed = false;
    settings.remote_disclosure_acknowledged = true;
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    Ok(to_ui_settings(settings))
}

#[tauri::command]
fn mark_onboarding_dismissed(app: AppHandle) -> Result<UiSettings, String> {
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    settings.onboarding_complete = true;
    settings.onboarding_dismissed = true;
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    Ok(to_ui_settings(settings))
}

/// Re-open the onboarding wizard from a completed state. Settings (endpoint,
/// key, hotkey) are preserved — only the onboarding gate is reset.
#[tauri::command]
fn restart_onboarding(app: AppHandle) -> Result<UiSettings, String> {
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    settings.onboarding_complete = false;
    settings.onboarding_dismissed = false;
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    Ok(to_ui_settings(settings))
}

/// Drive a platform-specific permission/readiness remediation from the UI.
#[tauri::command]
fn request_permission(kind: String) {
    platform::request_permission(&kind);
}

/// True when Accessibility is granted but stale for this process; the user must
/// relaunch before text insertion (CGEvent posting) starts working.
#[tauri::command]
fn accessibility_needs_relaunch() -> bool {
    platform::accessibility_needs_relaunch()
}

/// Relaunch so a freshly granted Accessibility permission takes effect.
#[tauri::command]
fn restart_app(app: AppHandle) {
    clear_realtime_warm(&app);
    app.restart();
}

#[tauri::command]
fn save_recognition_settings(
    app: AppHandle,
    endpoint_base_url: String,
    model: String,
) -> Result<UiSettings, String> {
    let endpoint = endpoint_base_url.trim();
    let model = model.trim();
    if endpoint.is_empty() {
        return Err("Endpoint base URL 不可為空".to_owned());
    }
    if model.is_empty() {
        return Err("Model 不可為空".to_owned());
    }
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    settings.endpoint_base_url = endpoint.to_owned();
    settings.model = model.to_owned();
    clear_realtime_warm(&app);
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    Ok(to_ui_settings(settings))
}

#[tauri::command]
fn save_hotkey_binding(app: AppHandle, binding: String) -> Result<UiSettings, String> {
    let parsed = hotkey::parse_binding(&binding).map_err(|error| hotkey_error_message(&error))?;
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    settings.hotkey = parsed.normalized.clone();
    settings.hotkey_binding = parsed;
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    register_hotkey(&app);
    Ok(to_ui_settings(settings))
}

fn hotkey_error_message(error: &str) -> String {
    match error {
        "capture-timeout" => "沒有捕捉到按鍵".to_owned(),
        "capture-cancelled" => "已取消熱鍵捕捉".to_owned(),
        "capture-hook-install-failed" => "無法啟動原生熱鍵捕捉".to_owned(),
        "unsupported-platform" => "此平台尚不支援原生熱鍵捕捉".to_owned(),
        "unsupported-low-level-hotkey" => {
            "此熱鍵不在支援清單內，請使用右 Ctrl、右 Alt、CapsLock+按鍵、F13-F24、AppsKey 或媒體鍵"
                .to_owned()
        }
        "reserved-hotkey-escape" => "Esc 保留給取消捕捉，不能設為語音熱鍵".to_owned(),
        "reserved-hotkey-capslock-single" => {
            "CapsLock 只能作為組合鍵 prefix，不能單鍵啟動".to_owned()
        }
        "reserved-hotkey-single-character" => {
            "單個字母或數字太容易誤觸，不能設為語音熱鍵".to_owned()
        }
        "reserved-hotkey-bare-shift" => "Shift 單鍵太容易干擾輸入，不能設為語音熱鍵".to_owned(),
        "reserved-hotkey-left-system-modifier" => {
            "左 Ctrl 單鍵會干擾常用系統操作，不能設為語音熱鍵".to_owned()
        }
        "reserved-hotkey-win" => "Win 鍵容易觸發系統行為，不能設為語音熱鍵".to_owned(),
        "reserved-hotkey-alt-f4" => "Alt+F4 是系統關閉視窗快捷鍵，不能設為語音熱鍵".to_owned(),
        "reserved-hotkey-alt-tab" => "Alt+Tab 是系統切換視窗快捷鍵，不能設為語音熱鍵".to_owned(),
        _ => "Hotkey binding 無法辨識".to_owned(),
    }
}

#[tauri::command]
fn reset_hotkey_binding(app: AppHandle) -> Result<UiSettings, String> {
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    settings.hotkey_binding = nyvox_core::settings::HotkeyBinding::default();
    settings.hotkey = settings.hotkey_binding.normalized.clone();
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    register_hotkey(&app);
    Ok(to_ui_settings(settings))
}

#[tauri::command]
async fn capture_hotkey_binding(app: AppHandle) -> Result<String, String> {
    let _ = app.global_shortcut().unregister_all();
    if let Some(runtime) = app.try_state::<hotkey::HotkeyRuntime>() {
        runtime.clear_low_level();
    }

    let captured = tauri::async_runtime::spawn_blocking(|| {
        hotkey::capture_next_binding(Duration::from_secs(8))
    })
    .await
    .map_err(|_| "Hotkey capture failed".to_owned())?;

    register_hotkey(&app);
    captured.map_err(|error| hotkey_error_message(&error))
}

#[tauri::command]
fn cancel_hotkey_capture() -> bool {
    hotkey::cancel_capture()
}

#[tauri::command]
fn start_hotkey_capture(app: AppHandle) -> Result<(), String> {
    let _ = app.global_shortcut().unregister_all();
    if let Some(runtime) = app.try_state::<hotkey::HotkeyRuntime>() {
        runtime.clear_low_level();
    }

    let (tx, rx) = std::sync::mpsc::channel();
    let runtime = app
        .try_state::<hotkey::HotkeyRuntime>()
        .ok_or_else(|| "Hotkey runtime unavailable".to_owned())?;
    runtime
        .start_capture(tx)
        .map_err(|error| hotkey_error_message(&error))?;

    let handle = app.clone();
    std::thread::spawn(move || {
        let result = rx
            .recv_timeout(Duration::from_secs(8))
            .unwrap_or_else(|_| Err("capture-timeout".to_owned()));
        if let Some(runtime) = handle.try_state::<hotkey::HotkeyRuntime>() {
            runtime.clear_capture();
        }
        register_hotkey(&handle);
        let payload = match result {
            Ok(binding) => match parse_captured_hotkey_binding(&binding) {
                Ok(parsed) => HotkeyCaptureResult {
                    ok: true,
                    binding: Some(parsed.normalized),
                    error: None,
                },
                Err(error) => HotkeyCaptureResult {
                    ok: false,
                    binding: None,
                    error: Some(hotkey_error_message(&error)),
                },
            },
            Err(error) => HotkeyCaptureResult {
                ok: false,
                binding: None,
                error: Some(hotkey_error_message(&error)),
            },
        };
        let _ = handle.emit("hotkey-capture-result", payload);
    });

    Ok(())
}

fn parse_captured_hotkey_binding(
    binding: &str,
) -> Result<nyvox_core::settings::HotkeyBinding, String> {
    hotkey::parse_binding(binding)
        .or_else(|_| hotkey::parse_binding(&generic_modifier_chord(binding)))
}

fn generic_modifier_chord(binding: &str) -> String {
    let parts = binding.split('+').collect::<Vec<_>>();
    if parts.len() <= 1 {
        return binding.to_owned();
    }
    parts
        .into_iter()
        .map(|part| match part {
            "LControl" | "RControl" => "Control",
            "LShift" | "RShift" => "Shift",
            "LAlt" | "RAlt" => "Alt",
            "LSuper" | "RSuper" => "Super",
            other => other,
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// Save (or clear, when empty) the API key in the platform credential store.
/// Returns whether a credential is present afterwards. The plaintext key never
/// round-trips to JS.
#[tauri::command]
fn save_api_key(app: AppHandle, api_key: String) -> Result<bool, String> {
    let trimmed = api_key.trim();
    if trimmed.is_empty() {
        clear_api_key(&app);
        clear_realtime_warm(&app);
        return Ok(current_credential(&app).is_some());
    }
    clear_realtime_warm(&app);
    store_api_key(&app, trimmed).map_err(|_| "無法寫入憑證儲存".to_owned())?;
    Ok(true)
}

#[tauri::command]
fn delete_api_key(app: AppHandle) -> Result<(), String> {
    clear_api_key(&app);
    clear_realtime_warm(&app);
    Ok(())
}

/// Assemble the engine config from settings + credential. Shared by the
/// connection test and the recognition runtime so both use identical request
/// assembly (endpoint derivation, auth, language).
pub(crate) fn build_engine_config(
    settings: &VoiceInputSettings,
    credential: &ApiKeyCredential,
) -> OpenAiCompatibleConfig {
    OpenAiCompatibleConfig {
        base_url: settings.endpoint_base_url.clone(),
        api_key: Some(credential.value.clone()),
        model: settings.model.clone(),
        realtime_model: Some(settings.model.clone()),
        language: settings.language,
        ..OpenAiCompatibleConfig::default()
    }
}

/// Probe the configured endpoint with the saved settings + credential and
/// report a stable result. Uses the real engine probe (one short HTTP request)
/// on a blocking task so the UI stays responsive.
#[tauri::command]
async fn test_recognition_connection(app: AppHandle) -> ConnectionTestResult {
    let settings = load_settings(&app);
    if settings.endpoint_base_url.trim().is_empty() || settings.model.trim().is_empty() {
        return ConnectionTestResult::failure(StableErrorCode::ConfigurationMissing);
    }
    let Some(credential) = current_credential(&app) else {
        return ConnectionTestResult::failure(StableErrorCode::CredentialMissing);
    };

    let probe = tauri::async_runtime::spawn_blocking(move || {
        let config = build_engine_config(&settings, &credential);
        let options = RecognitionOptions {
            language_preference: settings.language,
            model: None,
            prompt: None,
            partial_transcripts: false,
        };
        OpenAiCompatibleEngine::new(config).map(|engine| engine.probe_capabilities(&options))
    })
    .await;

    match probe {
        Ok(Ok(report)) => ConnectionTestResult::from_report(report),
        Ok(Err(code)) => ConnectionTestResult::failure(code),
        Err(_) => ConnectionTestResult::failure(StableErrorCode::Internal),
    }
}

#[tauri::command]
async fn test_realtime_streaming(app: AppHandle) -> RealtimeStreamingTestResult {
    let settings = load_settings(&app);
    let endpoint_host =
        nyvox_core::diagnostics::sanitize_endpoint_host(&settings.endpoint_base_url);
    if settings.endpoint_base_url.trim().is_empty() || settings.model.trim().is_empty() {
        return realtime_test_failure(
            &settings,
            endpoint_host,
            StableErrorCode::ConfigurationMissing,
        );
    }
    let Some(credential) = current_credential(&app) else {
        return realtime_test_failure(&settings, endpoint_host, StableErrorCode::CredentialMissing);
    };

    let credential_for_warm = credential.clone();
    let settings_for_probe = settings.clone();
    let endpoint_host_for_probe = endpoint_host.clone();
    let probe = tauri::async_runtime::spawn_blocking(move || {
        let config = build_engine_config(&settings_for_probe, &credential);
        let realtime_url = config.realtime_url()?;
        let realtime_endpoint_host = nyvox_core::diagnostics::sanitize_endpoint_host(&realtime_url);
        let recognition_options = RecognitionOptions {
            language_preference: settings_for_probe.language,
            model: None,
            prompt: None,
            partial_transcripts: true,
        };
        let realtime_model = config.realtime_model(&recognition_options)?;
        let engine = OpenAiCompatibleEngine::new(config)?;
        let options = RealtimeRecognitionOptions::from_recognition_options(
            &recognition_options,
            settings_for_probe.model.clone(),
            realtime_model.clone(),
        );
        let mut session = engine.open_realtime_session(&options)?;
        let mut counts = RealtimeSmokeEventCounts::default();
        let mut committed_item: Option<String> = None;
        let mut item_correlation = false;

        for index in 0..3 {
            session.append_audio(RealtimeAudioFrame {
                pcm_i16: vec![0; 2_400],
                format: nyvox_core::audio::CapturedAudioFormat {
                    sample_rate_hz: 24_000,
                    channels: 1,
                },
                capture_time: Duration::from_millis((index + 1) * 100),
            })?;
        }
        session.commit()?;

        for _ in 0..16 {
            match session.next_event()? {
                Some(RealtimeTranscriptEvent::Ready { .. }) => counts.ready += 1,
                Some(RealtimeTranscriptEvent::Committed { item_id }) => {
                    counts.committed += 1;
                    committed_item = Some(item_id);
                }
                Some(RealtimeTranscriptEvent::Delta { item_id, .. }) => {
                    counts.delta += 1;
                    if item_id.is_some() && item_id == committed_item {
                        item_correlation = true;
                    }
                }
                Some(RealtimeTranscriptEvent::Completed { item_id, .. }) => {
                    counts.completed += 1;
                    if item_id.is_some() && item_id == committed_item {
                        item_correlation = true;
                    }
                    break;
                }
                Some(RealtimeTranscriptEvent::Closed) => break,
                None => break,
            }
        }

        if counts.committed == 0 || counts.completed == 0 || !item_correlation {
            return Err(StableErrorCode::RealtimeProtocolError);
        }
        let diagnostics = session.diagnostics();
        let _ = session.close();
        let budget_misses = realtime_budget_misses(&diagnostics);

        Ok(RealtimeStreamingTestResult {
            ok: true,
            status: "verified_realtime".to_owned(),
            endpoint_host: endpoint_host_for_probe,
            realtime_endpoint_host,
            model: settings_for_probe.model,
            realtime_model,
            event_counts: counts,
            item_correlation,
            first_delta_ms: diagnostics.first_delta.map(|duration| duration.as_millis()),
            final_ms: diagnostics
                .committed_to_final
                .map(|duration| duration.as_millis()),
            budget_misses,
            error_code: None,
            message: "Realtime 串流驗證成功。".to_owned(),
        })
    })
    .await;

    match probe {
        Ok(Ok(result)) => {
            start_realtime_warm(app, settings, credential_for_warm);
            result
        }
        Ok(Err(code)) => realtime_test_failure(&settings, endpoint_host, code),
        Err(_) => realtime_test_failure(&settings, endpoint_host, StableErrorCode::Internal),
    }
}

fn start_realtime_warm(app: AppHandle, settings: VoiceInputSettings, credential: ApiKeyCredential) {
    if !realtime_warming_enabled(&settings) {
        clear_realtime_warm(&app);
        return;
    }
    let Some(inner) = app
        .try_state::<RealtimeWarmState>()
        .map(|state| Arc::clone(&state.inner))
    else {
        return;
    };
    let state = RealtimeWarmState { inner };
    let signature = realtime_warm_signature(&settings, &credential);
    std::thread::spawn(move || {
        let config = build_engine_config(&settings, &credential);
        let recognition_options = RecognitionOptions {
            language_preference: settings.language,
            model: None,
            prompt: None,
            partial_transcripts: true,
        };
        let realtime_model = match config.realtime_model(&recognition_options) {
            Ok(model) => model,
            Err(_) => return,
        };
        let engine = match OpenAiCompatibleEngine::new(config) {
            Ok(engine) => engine,
            Err(_) => return,
        };
        let options = RealtimeRecognitionOptions::from_recognition_options(
            &recognition_options,
            settings.model,
            realtime_model,
        );
        let session = match engine.open_realtime_session(&options) {
            Ok(session) => session,
            Err(_) => return,
        };
        let signature_for_expiry = signature.clone();
        let expires_at = Instant::now() + REALTIME_WARM_IDLE_TIMEOUT;
        state.store(WarmedRealtimeSession {
            signature,
            expires_at,
            session,
        });
        std::thread::sleep(REALTIME_WARM_IDLE_TIMEOUT);
        state.clear_if_expired(&signature_for_expiry, expires_at);
    });
}

fn realtime_test_failure(
    settings: &VoiceInputSettings,
    endpoint_host: String,
    code: StableErrorCode,
) -> RealtimeStreamingTestResult {
    let realtime_endpoint_host = OpenAiCompatibleConfig {
        base_url: settings.endpoint_base_url.clone(),
        ..OpenAiCompatibleConfig::default()
    }
    .realtime_url()
    .map(|url| nyvox_core::diagnostics::sanitize_endpoint_host(&url))
    .unwrap_or_default();

    RealtimeStreamingTestResult {
        ok: false,
        status: match code {
            StableErrorCode::RealtimeUnavailable => "batch_sse_only",
            _ => "failed",
        }
        .to_owned(),
        endpoint_host,
        realtime_endpoint_host,
        model: settings.model.clone(),
        realtime_model: settings.model.clone(),
        event_counts: RealtimeSmokeEventCounts::default(),
        item_correlation: false,
        first_delta_ms: None,
        final_ms: None,
        budget_misses: Vec::new(),
        error_code: Some(format!("{code:?}")),
        message: connection_message(code).to_owned(),
    }
}

fn realtime_budget_misses(
    diagnostics: &nyvox_core::engine::RealtimeSessionDiagnostics,
) -> Vec<String> {
    OptimizedVoiceInputDiagnostics::from_realtime_session(
        OptimizedVoiceInputStatus::VerifiedRealtime,
        &VoiceInputSettings::default(),
        VoiceInputSettings::default().model,
        diagnostics,
        OptimizedQueueDiagnostics::default(),
        OptimizedRealtimeEventCounts::default(),
        None,
    )
    .budget_misses
    .into_iter()
    .map(|miss| miss.stage.to_owned())
    .collect()
}

// ---------------------------------------------------------------------------
// HUD-window commands + lifecycle
// ---------------------------------------------------------------------------

/// Shared HUD show/hide arbitration. `hide_gen` invalidates any pending
/// delayed-hide when a newer event arrives, so back-to-back sessions keep the
/// HUD on screen instead of flickering.
#[derive(Default)]
struct HudLifecycle {
    hide_gen: Arc<AtomicU64>,
}

enum HudVisibility {
    Show,
    HideSoon,
    HideNow,
    Keep,
}

/// Pure mapping from a HUD state string to a window visibility action.
fn hud_visibility(hud_state: &str) -> HudVisibility {
    match hud_state {
        "recording" | "tail-finalizing" | "recognizing" | "inserting" | "failed-with-text" => {
            HudVisibility::Show
        }
        "success" | "cancelled" | "empty" => HudVisibility::HideSoon,
        "idle" => HudVisibility::HideNow,
        _ => HudVisibility::Keep,
    }
}

fn position_hud(app: &AppHandle, target_height: f64) {
    let Some(window) = app.get_webview_window(HUD_LABEL) else {
        return;
    };
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else {
        return;
    };
    let scale = monitor.scale_factor();
    let size = monitor.size();
    let origin = monitor.position();
    let width = (HUD_WIDTH * scale) as u32;
    let height = (target_height * scale) as u32;
    let margin = (HUD_BOTTOM_MARGIN * scale) as i32;
    let x = origin.x + (size.width as i32 - width as i32) / 2;
    let y = origin.y + size.height as i32 - height as i32 - margin;
    let _ = window.set_position(PhysicalPosition::new(x, y));
}

fn show_hud_window(app: &AppHandle, target_height: f64) {
    // Newer event: cancel any scheduled hide.
    app.state::<HudLifecycle>()
        .hide_gen
        .fetch_add(1, Ordering::SeqCst);
    if let Some(window) = app.get_webview_window(HUD_LABEL) {
        let _ = window.set_size(Size::Logical(LogicalSize::new(HUD_WIDTH, target_height)));
    }
    position_hud(app, target_height);
    if let Some(window) = app.get_webview_window(HUD_LABEL) {
        let _ = window.show();
        // Deliberately not calling set_focus: the HUD must not steal focus
        // from the user's active application.
    }
}

fn hide_hud_window(app: &AppHandle) {
    app.state::<HudLifecycle>()
        .hide_gen
        .fetch_add(1, Ordering::SeqCst);
    if let Some(window) = app.get_webview_window(HUD_LABEL) {
        let _ = window.hide();
    }
}

fn schedule_hide(app: &AppHandle, delay_ms: u64) {
    let holder = app.state::<HudLifecycle>().hide_gen.clone();
    let token = holder.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(delay_ms));
        if holder.load(Ordering::SeqCst) == token {
            if let Some(window) = app.get_webview_window(HUD_LABEL) {
                let _ = window.hide();
            }
        }
    });
}

/// Broadcast a session event to the HUD window and apply the show/hide rule.
/// This is the seam the capture/recognition runtime calls for each event.
pub fn dispatch_session_event(app: &AppHandle, payload: SessionEventPayload) {
    let target_height = if payload.hud_state == "failed-with-text" {
        HUD_RECOVERY_HEIGHT
    } else {
        HUD_DEFAULT_HEIGHT
    };

    if let Some(window) = app.get_webview_window(HUD_LABEL) {
        let _ = window.set_size(Size::Logical(LogicalSize::new(HUD_WIDTH, target_height)));
    }
    position_hud(app, target_height);

    match hud_visibility(&payload.hud_state) {
        HudVisibility::Show => show_hud_window(app, target_height),
        // Success lingers longer so the recognized text is readable.
        HudVisibility::HideSoon => {
            let delay = if payload.hud_state == "success" {
                HUD_SUCCESS_HIDE_DELAY_MS
            } else {
                HUD_HIDE_DELAY_MS
            };
            schedule_hide(app, delay);
        }
        HudVisibility::HideNow => hide_hud_window(app),
        HudVisibility::Keep => {}
    }
    let _ = app.emit_to(HUD_LABEL, "session-event", payload);
}

#[tauri::command]
fn show_hud(app: AppHandle) {
    show_hud_window(&app, HUD_DEFAULT_HEIGHT);
}

#[tauri::command]
fn hide_hud(app: AppHandle) {
    hide_hud_window(&app);
}

#[tauri::command]
fn dismiss_hud(app: AppHandle) {
    hide_hud_window(&app);
}

#[tauri::command]
fn cancel_active_session(app: AppHandle) {
    if let Some(channel) = app.try_state::<CaptureChannel>() {
        channel.send(capture::CaptureCommand::Cancel);
    }
}

#[tauri::command]
fn retry_insertion(app: AppHandle, text: String) {
    std::thread::spawn(move || {
        let res = platform::retry_insertion(text);
        match res.status {
            InsertionStatus::Inserted => {
                capture::emit(
                    &app,
                    "final-transcript",
                    "success",
                    Some(res.preserved_text),
                    None,
                    Some("已插入".to_owned()),
                );
            }
            InsertionStatus::Failed(code) => {
                capture::emit_failure(&app, code, &res.preserved_text);
            }
            _ => {}
        }
    });
}

#[tauri::command]
fn adjust_hud_height(app: AppHandle, height: f64) {
    if let Some(window) = app.get_webview_window(HUD_LABEL) {
        let _ = window.set_size(Size::Logical(LogicalSize::new(HUD_WIDTH, height)));
        position_hud(&app, height);
    }
}

// ---------------------------------------------------------------------------
// Self-window focus targeting
// ---------------------------------------------------------------------------

/// Every Tauri window Nyvox owns. Used so the insertion path never targets the
/// settings or HUD windows (which would type Nyvox's output back into itself).
const NYVOX_WINDOW_LABELS: [&str; 2] = [MAIN_LABEL, HUD_LABEL];

/// Map the currently focused window label to an insertion [`FocusTarget`].
/// The future capture runtime calls this with the OS-focused window so that
/// `output_mode_for_focus` forces clipboard-only (never auto-insert) whenever
/// any Nyvox window — settings or HUD — holds focus.
pub fn focus_target_for_label(focused_label: Option<&str>) -> nyvox_core::insertion::FocusTarget {
    use nyvox_core::insertion::FocusTarget;
    match focused_label {
        Some(label) if NYVOX_WINDOW_LABELS.contains(&label) => FocusTarget::NyvoxWindow,
        Some(_) => FocusTarget::ExternalApplication,
        None => FocusTarget::NoActiveTarget,
    }
}

// ---------------------------------------------------------------------------
// App entry
// ---------------------------------------------------------------------------

fn register_hotkey(app: &AppHandle) {
    let settings = load_settings(app);
    if let Some(channel) = app
        .try_state::<CaptureChannel>()
        .and_then(|channel| channel.sender())
    {
        let diagnostics =
            hotkey::register_activation_hotkey(app, &settings.hotkey_binding, channel);
        if !diagnostics.registered {
            eprintln!(
                "[hotkey] '{}' could not be registered; remediation={}",
                settings.hotkey_binding.normalized, diagnostics.remediation
            );
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use tauri_plugin_global_shortcut::ShortcutState;

    tauri::Builder::default()
        .plugin(tauri_plugin_keyring::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if let Some(channel) = app.try_state::<CaptureChannel>() {
                        match event.state {
                            ShortcutState::Pressed => {
                                channel.send(capture::CaptureCommand::Pressed)
                            }
                            ShortcutState::Released => {
                                channel.send(capture::CaptureCommand::Released)
                            }
                        }
                    }
                })
                .build(),
        )
        .manage(HudLifecycle::default())
        .manage(HotkeyStatus::default())
        .manage(hotkey::HotkeyRuntime::default())
        .manage(RealtimeWarmState::default())
        .invoke_handler(tauri::generate_handler![
            // settings window
            get_voice_input_settings,
            get_voice_input_diagnostics,
            mark_onboarding_complete,
            mark_onboarding_dismissed,
            restart_onboarding,
            request_permission,
            accessibility_needs_relaunch,
            restart_app,
            capture_hotkey_binding,
            start_hotkey_capture,
            cancel_hotkey_capture,
            save_hotkey_binding,
            reset_hotkey_binding,
            save_recognition_settings,
            save_api_key,
            delete_api_key,
            test_recognition_connection,
            test_realtime_streaming,
            // HUD window
            show_hud,
            hide_hud,
            dismiss_hud,
            cancel_active_session,
            retry_insertion,
            adjust_hud_height,
        ])
        .on_window_event(|window, event| {
            if window_event_should_clear_realtime_warm(event) {
                clear_realtime_warm(&window.app_handle());
            }
            // Closing the settings window hides it instead of quitting; the
            // background listener and HUD stay alive. Quit is the app menu's job.
            if window.label() == MAIN_LABEL {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .setup(|app| {
            let handle = app.handle().clone();
            let sender = capture::start_capture_worker(&handle);
            app.manage(CaptureChannel(Mutex::new(sender)));
            register_hotkey(&handle);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    struct CloseCountingRealtimeSession {
        closes: Arc<AtomicU64>,
    }

    impl RealtimeTranscriptionSession for CloseCountingRealtimeSession {
        fn append_audio(&mut self, _frame: RealtimeAudioFrame) -> Result<(), StableErrorCode> {
            Ok(())
        }

        fn commit(&mut self) -> Result<(), StableErrorCode> {
            Ok(())
        }

        fn next_event(&mut self) -> Result<Option<RealtimeTranscriptEvent>, StableErrorCode> {
            Ok(None)
        }

        fn close(&mut self) -> Result<(), StableErrorCode> {
            self.closes.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        fn diagnostics(&self) -> nyvox_core::engine::RealtimeSessionDiagnostics {
            nyvox_core::engine::RealtimeSessionDiagnostics::default()
        }
    }

    #[test]
    fn active_states_show_the_hud() {
        assert!(matches!(hud_visibility("recording"), HudVisibility::Show));
        assert!(matches!(hud_visibility("recognizing"), HudVisibility::Show));
        assert!(matches!(hud_visibility("inserting"), HudVisibility::Show));
    }

    #[test]
    fn failure_with_text_keeps_hud_open() {
        assert!(matches!(
            hud_visibility("failed-with-text"),
            HudVisibility::Show
        ));
    }

    #[test]
    fn terminal_states_hide_soon() {
        assert!(matches!(hud_visibility("success"), HudVisibility::HideSoon));
        assert!(matches!(
            hud_visibility("cancelled"),
            HudVisibility::HideSoon
        ));
        assert!(matches!(hud_visibility("empty"), HudVisibility::HideSoon));
    }

    #[test]
    fn idle_hides_now_and_unknown_keeps() {
        assert!(matches!(hud_visibility("idle"), HudVisibility::HideNow));
        assert!(matches!(hud_visibility("whatever"), HudVisibility::Keep));
    }

    #[test]
    fn nyvox_windows_are_self_targets() {
        use nyvox_core::insertion::FocusTarget;
        assert_eq!(
            focus_target_for_label(Some(MAIN_LABEL)),
            FocusTarget::NyvoxWindow
        );
        assert_eq!(
            focus_target_for_label(Some(HUD_LABEL)),
            FocusTarget::NyvoxWindow
        );
    }

    #[test]
    fn external_and_none_focus_are_not_self_targets() {
        use nyvox_core::insertion::FocusTarget;
        assert_eq!(
            focus_target_for_label(Some("com.apple.TextEdit")),
            FocusTarget::ExternalApplication
        );
        assert_eq!(focus_target_for_label(None), FocusTarget::NoActiveTarget);
    }

    #[test]
    fn focus_on_nyvox_window_forces_clipboard_only() {
        use nyvox_core::insertion::{output_mode_for_focus, OutputMode};
        // A hotkey fired while the settings or HUD window is focused must never
        // auto-insert back into Nyvox.
        for label in [MAIN_LABEL, HUD_LABEL] {
            let target = focus_target_for_label(Some(label));
            assert_eq!(
                output_mode_for_focus(OutputMode::AutoInsert, target),
                OutputMode::ClipboardOnly
            );
        }
    }

    #[test]
    fn connection_messages_are_non_empty_for_known_codes() {
        for code in [
            StableErrorCode::ConfigurationMissing,
            StableErrorCode::CredentialMissing,
            StableErrorCode::ProviderAuthFailed,
            StableErrorCode::NetworkUnreachable,
            StableErrorCode::RecognitionTimeout,
            StableErrorCode::ProviderIncompatible,
            StableErrorCode::Internal,
        ] {
            assert!(!connection_message(code).is_empty());
        }
    }

    #[test]
    fn classification_labels_are_stable() {
        assert_eq!(
            classification_label(ProviderCapabilityClassification::BatchOnly),
            "batch-only"
        );
        assert_eq!(
            classification_label(ProviderCapabilityClassification::BatchSse),
            "batch+sse"
        );
        assert_eq!(
            classification_label(ProviderCapabilityClassification::Realtime),
            "realtime"
        );
    }

    #[test]
    fn failure_result_carries_code_and_message() {
        let r = ConnectionTestResult::failure(StableErrorCode::ProviderAuthFailed);
        assert!(!r.ok);
        assert_eq!(r.error_code.as_deref(), Some("ProviderAuthFailed"));
        assert!(!r.message.is_empty());
        assert!(r.classification.is_none());
    }

    #[test]
    fn hotkey_status_records_and_clears_failure() {
        let status = HotkeyStatus::default();
        assert!(!status.failed());
        status.record_failure("conflict".to_owned(), hotkey::HotkeyDiagnostics::default());
        assert!(status.failed());
        status.record_success(hotkey::HotkeyDiagnostics::default());
        assert!(!status.failed());
    }

    #[test]
    fn credential_store_errors_map_to_stable_code() {
        let result: Result<(), StableErrorCode> =
            map_credential_store_error::<(), _>(Err("backend unavailable"));
        assert_eq!(result, Err(StableErrorCode::CredentialStorageUnavailable));
    }

    #[test]
    fn realtime_budget_misses_are_privacy_safe_stage_names() {
        let misses = realtime_budget_misses(&nyvox_core::engine::RealtimeSessionDiagnostics {
            connection_ready: Some(Duration::from_millis(1_250)),
            first_audio_append: Some(Duration::from_millis(75)),
            first_delta: Some(Duration::from_millis(750)),
            committed_to_final: Some(Duration::from_millis(900)),
            ..nyvox_core::engine::RealtimeSessionDiagnostics::default()
        });
        assert_eq!(
            misses,
            vec![
                "realtime_ready",
                "first_audio_append",
                "first_delta",
                "commit_to_final"
            ]
        );
    }

    #[test]
    fn realtime_smoke_failure_uses_stable_status_without_content() {
        let settings = VoiceInputSettings::default();

        let missing_credential = realtime_test_failure(
            &settings,
            "api.openai.com".to_owned(),
            StableErrorCode::CredentialMissing,
        );
        assert!(!missing_credential.ok);
        assert_eq!(missing_credential.status, "failed");
        assert_eq!(
            missing_credential.error_code.as_deref(),
            Some("CredentialMissing")
        );
        assert_eq!(missing_credential.event_counts.completed, 0);

        let batch_sse_only = realtime_test_failure(
            &settings,
            "api.openai.com".to_owned(),
            StableErrorCode::RealtimeUnavailable,
        );
        assert_eq!(batch_sse_only.status, "batch_sse_only");
        assert!(batch_sse_only
            .realtime_endpoint_host
            .contains("api.openai.com"));
    }

    #[test]
    fn realtime_warm_state_reuses_only_matching_unexpired_session() {
        let state = RealtimeWarmState::default();
        let session =
            nyvox_core::mocks::MockRealtimeTranscriptionSession::new("ok".to_owned(), Vec::new());
        state.store(WarmedRealtimeSession {
            signature: "endpoint\nmodel".to_owned(),
            expires_at: Instant::now() + Duration::from_secs(1),
            session: Box::new(session),
        });

        assert!(state.take_matching("other").is_none());

        let session =
            nyvox_core::mocks::MockRealtimeTranscriptionSession::new("ok".to_owned(), Vec::new());
        state.store(WarmedRealtimeSession {
            signature: "endpoint\nmodel".to_owned(),
            expires_at: Instant::now() + Duration::from_secs(1),
            session: Box::new(session),
        });

        assert!(state.take_matching("endpoint\nmodel").is_some());
        assert!(state.take_matching("endpoint\nmodel").is_none());
    }

    #[test]
    fn realtime_warm_state_expires_and_clears_without_audio() {
        let state = RealtimeWarmState::default();
        let session =
            nyvox_core::mocks::MockRealtimeTranscriptionSession::new("ok".to_owned(), Vec::new());
        state.store(WarmedRealtimeSession {
            signature: "signature".to_owned(),
            expires_at: Instant::now() - Duration::from_secs(1),
            session: Box::new(session),
        });
        assert!(state.take_matching("signature").is_none());

        let session =
            nyvox_core::mocks::MockRealtimeTranscriptionSession::new("ok".to_owned(), Vec::new());
        state.store(WarmedRealtimeSession {
            signature: "signature".to_owned(),
            expires_at: Instant::now() + Duration::from_secs(1),
            session: Box::new(session),
        });
        state.clear();
        assert!(state.take_matching("signature").is_none());
    }

    #[test]
    fn realtime_warm_state_proactively_closes_idle_expired_session() {
        let state = RealtimeWarmState::default();
        let closes = Arc::new(AtomicU64::new(0));
        let expires_at = Instant::now() - Duration::from_millis(1);
        state.store(WarmedRealtimeSession {
            signature: "signature".to_owned(),
            expires_at,
            session: Box::new(CloseCountingRealtimeSession {
                closes: Arc::clone(&closes),
            }),
        });

        state.clear_if_expired("signature", expires_at);

        assert_eq!(closes.load(Ordering::SeqCst), 1);
        assert!(state.take_matching("signature").is_none());
    }

    #[test]
    fn realtime_warm_state_does_not_clear_newer_warm_on_stale_idle_timer() {
        let state = RealtimeWarmState::default();
        let stale_closes = Arc::new(AtomicU64::new(0));
        let fresh_closes = Arc::new(AtomicU64::new(0));
        let stale_expires_at = Instant::now() - Duration::from_millis(1);
        let fresh_expires_at = Instant::now() + Duration::from_secs(1);
        state.store(WarmedRealtimeSession {
            signature: "signature".to_owned(),
            expires_at: stale_expires_at,
            session: Box::new(CloseCountingRealtimeSession {
                closes: Arc::clone(&stale_closes),
            }),
        });
        state.store(WarmedRealtimeSession {
            signature: "signature".to_owned(),
            expires_at: fresh_expires_at,
            session: Box::new(CloseCountingRealtimeSession {
                closes: Arc::clone(&fresh_closes),
            }),
        });

        state.clear_if_expired("signature", stale_expires_at);

        assert_eq!(stale_closes.load(Ordering::SeqCst), 1);
        assert_eq!(fresh_closes.load(Ordering::SeqCst), 0);
        assert!(state.take_matching("signature").is_some());
    }

    #[test]
    fn realtime_warming_respects_privacy_acknowledgement() {
        let mut settings = VoiceInputSettings {
            remote_disclosure_acknowledged: false,
            ..VoiceInputSettings::default()
        };
        assert!(!realtime_warming_enabled(&settings));

        settings.remote_disclosure_acknowledged = true;
        assert!(realtime_warming_enabled(&settings));
    }
}
