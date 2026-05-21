mod capture;
mod hotkey;
mod platform;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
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
    ApiKeyCredential, ApiKeyStore, CredentialSource, EndpointProfile, PathPreference,
    PersistentSettingsStore, VoiceInputSettings, DEFAULT_FALLBACK_MODEL,
};
use nyvox_core::types::{RecognitionOptions, StableErrorCode, UploadEncoderKind};
use nyvox_engine_openai::{
    catalog_lookup, EndpointCapabilityReport, OpenAiCompatibleConfig, OpenAiCompatibleEngine,
};
use serde::Serialize;
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::{TrayIcon, TrayIconBuilder},
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, Size, WindowEvent, Wry,
};
use tauri_plugin_global_shortcut::GlobalShortcutExt;
use tauri_plugin_keyring::KeyringExt;

const HUD_LABEL: &str = "hud";
const MAIN_LABEL: &str = "main";
const TRAY_MENU_OPEN_SETTINGS: &str = "open-settings";
const TRAY_MENU_START_AT_LOGIN: &str = "start-at-login";
const TRAY_MENU_PAUSE: &str = "pause-listening";
const TRAY_MENU_QUIT: &str = "quit-nyvox";
const AUTOSTART_ARG: &str = "--nyvox-autostart";
const HUD_HIDE_DELAY_MS: u64 = 600;
const HUD_SUCCESS_HIDE_DELAY_MS: u64 = 1800;
const HUD_BOTTOM_MARGIN: f64 = 120.0;
const HUD_WIDTH: f64 = 280.0;
const HUD_DEFAULT_HEIGHT: f64 = 52.0;
const HUD_RECOVERY_HEIGHT: f64 = 154.0;

// macOS: the NSPanel class used for the HUD. Never becomes the key window, so it
// cannot steal keyboard focus from the user's active app while dictating.
#[cfg(target_os = "macos")]
tauri_nspanel::tauri_panel! {
    panel!(HudPanel {
        config: {
            can_become_key_window: false,
            is_floating_panel: true
        }
    })
}

const KEYRING_SERVICE: &str = "dev.nyvox.app";
const KEYRING_USER: &str = "openai-api-key";
/// How long a warm realtime session is held before the maintainer refreshes it.
/// Kept under the provider's ~60-minute realtime session-duration limit so a warm
/// session is replaced before the server would drop it. The session is idle while
/// held (no audio appended), so this hold is cost-free.
const REALTIME_WARM_SESSION_TTL: Duration = Duration::from_secs(50 * 60);
/// Maintainer poll cadence. While a fresh session is held this is a cheap state
/// peek (no settings/credential I/O); once the session is consumed or expires the
/// next poll re-opens, so the next utterance is warm again within this window.
const REALTIME_WARM_POLL: Duration = Duration::from_secs(2);
/// Back-off after a failed warm open (e.g. transient network) before retrying.
const REALTIME_WARM_RETRY_BACKOFF: Duration = Duration::from_secs(5);
/// Settings-side connection probes should fail fast; real recognition keeps the
/// engine default timeout through `build_engine_config`.
const CONNECTION_PROBE_TIMEOUT: Duration = Duration::from_secs(8);
const CONNECTION_COMMAND_TIMEOUT: Duration = Duration::from_secs(18);

// ---------------------------------------------------------------------------
// UI DTOs (mirror ui/src/lib/types.ts)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize)]
struct UiSettings {
    activation_mode: &'static str,
    /// UI display locale: the sentinel "system" (follow OS) or a supported tag.
    locale: String,
    /// Appearance theme preference: "system" (follow OS), "light", or "dark".
    theme: String,
    hotkey: String,
    hotkey_binding: String,
    hotkey_binding_label: String,
    hotkey_label_style: &'static str,
    hotkey_backend_preference: &'static str,
    hotkey_capture_strategy: &'static str,
    endpoint_base_url: String,
    endpoint_host: String,
    /// Primary recognition model.
    model: String,
    /// Batch-fallback model used when the primary model has no batch path.
    fallback_model: String,
    /// OpenAI(default) vs custom-endpoint toggle.
    custom_endpoint: bool,
    /// Experience path preference ("robust" / "realtime").
    path_preference: &'static str,
    platform: &'static str,
    credential_store_label: &'static str,
    language_profile: &'static str,
    partial_transcripts: bool,
    output_mode: &'static str,
    launch_at_login: bool,
    listening_paused: bool,
    desktop_integration_available: bool,
    onboarding_complete: bool,
    remote_disclosure_acknowledged: bool,
    raw_audio_retention: &'static str,
    /// Free-text recognition prompt (language guidance lives here).
    prompt: String,
    /// Reveals advanced diagnostics / implementation-detail UI when true.
    developer_mode: bool,
    /// Faithful output script normalization: "off" / "traditional" / "simplified".
    output_script: &'static str,
    /// Insert spaces between CJK and adjacent half-width content.
    auto_spacing: bool,
    /// Punctuation width normalization: "off" / "full-width".
    punctuation_width: &'static str,
    /// Opt-in: whether the active foreground window title may be sent to the
    /// remote provider as recognition context.
    share_active_window_title: bool,
    /// Resolved endpoint profile for the *current* endpoint/model from the
    /// persisted resolution (fields are defaults / `false` when stale).
    profile: UiEndpointProfile,
}

/// Mirror of the persisted endpoint profile for the UI: supported paths, the
/// working realtime session shape, batch-fallback availability, and whether the
/// profile is fresh for the current endpoint/model.
#[derive(Clone, Debug, Serialize)]
struct UiEndpointProfile {
    /// True when the persisted profile was measured against the current
    /// endpoint/model (otherwise stale / never resolved).
    fresh: bool,
    resolved: bool,
    batch_supported: bool,
    sse_supported: bool,
    realtime_supported: bool,
    realtime_shape: &'static str,
    has_batch_fallback: bool,
    /// True only when more than one path is proven (path-preference control is
    /// shown).
    offers_path_choice: bool,
    /// True when the primary model is realtime-only (fallback-model control is
    /// shown).
    realtime_only: bool,
    /// Plain capability label for dev display.
    capability_label: &'static str,
}

impl UiEndpointProfile {
    fn from_settings(settings: &VoiceInputSettings) -> Self {
        let fresh = settings.profile_is_fresh();
        let profile = settings.fresh_profile();
        Self {
            fresh,
            resolved: profile.resolved,
            batch_supported: profile.batch_supported,
            sse_supported: profile.sse_supported,
            realtime_supported: profile.realtime_supported,
            realtime_shape: profile.realtime_shape.as_str(),
            has_batch_fallback: profile.has_batch_fallback,
            offers_path_choice: profile.offers_path_choice(),
            realtime_only: profile.resolved
                && profile.realtime_supported
                && !profile.batch_supported,
            capability_label: profile.capability_label(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
struct UiDiagnostics {
    microphone_ready: bool,
    accessibility_ready: bool,
    input_monitoring_ready: bool,
    endpoint_host: String,
    credential_present: bool,
    credential_source: &'static str,
    /// Plain capability label for the current endpoint/model.
    provider_capability: &'static str,
    /// True when the profile is stale (config changed since it was measured).
    profile_stale: bool,
    profile: UiEndpointProfile,
    /// Path preference in effect ("robust" / "realtime").
    path_preference: &'static str,
    optimized_streaming_status: &'static str,
    realtime_endpoint_host: String,
    model: String,
    fallback_model: String,
    selected_upload_encoder: &'static str,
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
    menu_bar_available: bool,
    launch_at_login_enabled: bool,
    launch_at_login_remediation: &'static str,
    listening_paused: bool,
    desktop_integration_available: bool,
    native_insertion_diagnostics_available: bool,
    insertion_path_diagnostics_available: bool,
    insertion_path: &'static str,
    insertion_status: &'static str,
    insertion_error_code: Option<&'static str>,
    insertion_clipboard_snapshots_saved: u64,
    insertion_clipboard_restores_completed: u64,
    local_session_events: Vec<UiLocalSessionDiagnosticEvent>,
}

#[derive(Clone, Debug, Serialize)]
struct UiLocalSessionDiagnosticEvent {
    sequence: u64,
    kind: String,
    hud_state: String,
    text_present: bool,
    /// Recognized/inserted text. Populated ONLY in developer mode (in-memory
    /// dev-only buffer; never persisted or uploaded). Lets developers see the
    /// actual post-processed output (e.g. 繁簡 conversion, spacing) for debugging.
    text: Option<String>,
    error_code: Option<String>,
    message: Option<String>,
    endpoint_host: Option<String>,
    dropped_audio_level_events: u64,
    /// Dev-only bounded active application context + title-context prompt delivery.
    active_context: Option<ActiveContextDiagnostics>,
}

/// Result of validating a captured candidate without registering or saving it,
/// so the UI can show the normalized label or the localized reason immediately.
#[derive(Clone, Debug, Serialize)]
struct HotkeyValidation {
    ok: bool,
    normalized: Option<String>,
    label: Option<String>,
    error: Option<String>,
}

/// A model offered for selection in the OpenAI dropdown: a discovered id that
/// matched the built-in catalog, annotated with its metadata. Non-catalog ids
/// are filtered out (custom endpoints use manual entry instead), so `in_catalog`
/// is always true here.
#[derive(Clone, Debug, Serialize)]
struct ModelChoice {
    id: String,
    in_catalog: bool,
    recommended: bool,
    speed_hint: String,
    streaming_hint: String,
    batch_supported: bool,
    sse_supported: bool,
    realtime_supported: bool,
    realtime_only: bool,
}

/// Result of `discover_models`: an auth + reachability check folded into model
/// discovery. On success, `models` is `GET /v1/models` ∩ catalog plus unknown
/// ids as plain entries.
#[derive(Clone, Debug, Serialize)]
struct DiscoverModelsResult {
    ok: bool,
    error_code: Option<String>,
    message: String,
    /// True when `/v1/models` was unavailable so the UI should fall back to
    /// free-text model entry.
    discovery_unavailable: bool,
    models: Vec<ModelChoice>,
    /// The recommended default model id to preselect, if any.
    default_model: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
struct ConnectionTestResult {
    ok: bool,
    /// Plain capability label ("realtime" / "realtime-only" / "batch+sse" /
    /// "batch-only" / "unknown").
    classification: Option<String>,
    error_code: Option<String>,
    message: String,
    warnings: Vec<String>,
    /// True when the result was resolved from the catalog with zero probe.
    from_catalog: bool,
}

/// One-shot result for the consolidated `connect_recognition` flow: the updated
/// settings, the discovered model list (empty for custom endpoints / unavailable
/// discovery), and the capability resolution. The frontend awaits this single
/// call instead of orchestrating save → discover → resolve itself.
#[derive(Clone, Debug, Serialize)]
struct ConnectRecognitionResult {
    settings: UiSettings,
    models: Vec<ModelChoice>,
    discovery_unavailable: bool,
    connection: ConnectionTestResult,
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

#[derive(Default)]
struct DesktopIntegrationState {
    listening_paused: AtomicBool,
    menu_bar_available: AtomicBool,
    tray: Mutex<Option<TrayIcon>>,
    open_item: Mutex<Option<MenuItem<Wry>>>,
    start_at_login_item: Mutex<Option<CheckMenuItem<Wry>>>,
    pause_item: Mutex<Option<CheckMenuItem<Wry>>>,
    quit_item: Mutex<Option<MenuItem<Wry>>>,
    labels: Mutex<TrayLabels>,
}

/// Localized text for the macOS menu-bar status item, picked per UI locale.
#[derive(Clone, Copy)]
struct TrayLabels {
    open_settings: &'static str,
    start_at_login: &'static str,
    pause_listening: &'static str,
    quit: &'static str,
    tooltip_listening: &'static str,
    tooltip_paused: &'static str,
}

impl Default for TrayLabels {
    fn default() -> Self {
        tray_labels("en")
    }
}

fn tray_labels(locale: &str) -> TrayLabels {
    match locale {
        "zh-TW" => TrayLabels {
            open_settings: "開啟設定",
            start_at_login: "登入時啟動",
            pause_listening: "暫停聆聽",
            quit: "結束 Nyvox",
            tooltip_listening: "Nyvox 聆聽中",
            tooltip_paused: "Nyvox 已暫停",
        },
        "zh-CN" => TrayLabels {
            open_settings: "打开设置",
            start_at_login: "登录时启动",
            pause_listening: "暂停聆听",
            quit: "退出 Nyvox",
            tooltip_listening: "Nyvox 聆听中",
            tooltip_paused: "Nyvox 已暂停",
        },
        "ja" => TrayLabels {
            open_settings: "設定を開く",
            start_at_login: "ログイン時に起動",
            pause_listening: "待ち受けを一時停止",
            quit: "Nyvox を終了",
            tooltip_listening: "Nyvox 待ち受け中",
            tooltip_paused: "Nyvox 一時停止中",
        },
        "ko" => TrayLabels {
            open_settings: "설정 열기",
            start_at_login: "로그인 시 실행",
            pause_listening: "대기 일시 정지",
            quit: "Nyvox 종료",
            tooltip_listening: "Nyvox 대기 중",
            tooltip_paused: "Nyvox 일시 정지됨",
        },
        "es" => TrayLabels {
            open_settings: "Abrir Ajustes",
            start_at_login: "Iniciar al arrancar sesión",
            pause_listening: "Pausar escucha",
            quit: "Salir de Nyvox",
            tooltip_listening: "Nyvox escuchando",
            tooltip_paused: "Nyvox en pausa",
        },
        _ => TrayLabels {
            open_settings: "Open Settings",
            start_at_login: "Start at Login",
            pause_listening: "Pause Listening",
            quit: "Quit Nyvox",
            tooltip_listening: "Nyvox listening",
            tooltip_paused: "Nyvox paused",
        },
    }
}

/// Resolve the stored UI locale preference ("system" or a tag) to a concrete
/// supported tag for native (Rust-built) surfaces like the menu bar.
fn resolve_native_locale(pref: &str) -> &'static str {
    let candidate = if pref == "system" {
        sys_locale::get_locale().unwrap_or_default()
    } else {
        pref.to_owned()
    };
    let lower = candidate.to_lowercase();
    if lower.starts_with("ja") {
        return "ja";
    }
    if lower.starts_with("ko") {
        return "ko";
    }
    if lower.starts_with("es") {
        return "es";
    }
    if lower.starts_with("zh") {
        return if lower.contains("tw") || lower.contains("hk") || lower.contains("hant") {
            "zh-TW"
        } else {
            "zh-CN"
        };
    }
    "en"
}

impl DesktopIntegrationState {
    fn listening_paused(&self) -> bool {
        self.listening_paused.load(Ordering::SeqCst)
    }

    fn set_listening_paused(&self, paused: bool) {
        self.listening_paused.store(paused, Ordering::SeqCst);
    }

    fn menu_bar_available(&self) -> bool {
        self.menu_bar_available.load(Ordering::SeqCst)
    }

    fn set_menu_bar_available(&self, available: bool) {
        self.menu_bar_available.store(available, Ordering::SeqCst);
    }

    fn set_tray(&self, tray: TrayIcon) {
        if let Ok(mut current) = self.tray.lock() {
            *current = Some(tray);
        }
        self.set_menu_bar_available(true);
    }

    fn set_menu_items(
        &self,
        open: MenuItem<Wry>,
        start_at_login: CheckMenuItem<Wry>,
        pause: CheckMenuItem<Wry>,
        quit: MenuItem<Wry>,
        labels: TrayLabels,
    ) {
        if let Ok(mut current) = self.open_item.lock() {
            *current = Some(open);
        }
        if let Ok(mut current) = self.start_at_login_item.lock() {
            *current = Some(start_at_login);
        }
        if let Ok(mut current) = self.pause_item.lock() {
            *current = Some(pause);
        }
        if let Ok(mut current) = self.quit_item.lock() {
            *current = Some(quit);
        }
        if let Ok(mut current) = self.labels.lock() {
            *current = labels;
        }
    }

    /// Re-label the menu-bar items and tooltip when the UI locale changes.
    fn relabel(&self, labels: TrayLabels) {
        if let Ok(current) = self.open_item.lock() {
            if let Some(item) = current.as_ref() {
                let _ = item.set_text(labels.open_settings);
            }
        }
        if let Ok(current) = self.start_at_login_item.lock() {
            if let Some(item) = current.as_ref() {
                let _ = item.set_text(labels.start_at_login);
            }
        }
        if let Ok(current) = self.pause_item.lock() {
            if let Some(item) = current.as_ref() {
                let _ = item.set_text(labels.pause_listening);
            }
        }
        if let Ok(current) = self.quit_item.lock() {
            if let Some(item) = current.as_ref() {
                let _ = item.set_text(labels.quit);
            }
        }
        if let Ok(mut current) = self.labels.lock() {
            *current = labels;
        }
        self.update_tray_tooltip();
    }

    fn update_start_at_login_item(&self, enabled: bool) {
        if let Ok(current) = self.start_at_login_item.lock() {
            if let Some(item) = current.as_ref() {
                let _ = item.set_checked(enabled);
            }
        }
    }

    fn update_pause_item(&self) {
        if let Ok(current) = self.pause_item.lock() {
            if let Some(item) = current.as_ref() {
                let _ = item.set_checked(self.listening_paused());
            }
        }
    }

    fn update_tray_tooltip(&self) {
        let labels = self.labels.lock().map(|g| *g).unwrap_or_default();
        if let Ok(current) = self.tray.lock() {
            if let Some(tray) = current.as_ref() {
                let tooltip = if self.listening_paused() {
                    labels.tooltip_paused
                } else {
                    labels.tooltip_listening
                };
                let _ = tray.set_tooltip(Some(tooltip));
            }
        }
    }
}

impl ConnectionTestResult {
    fn failure(code: StableErrorCode) -> Self {
        Self {
            ok: false,
            classification: None,
            error_code: Some(format!("{code:?}")),
            message: connection_message(code).to_owned(),
            warnings: Vec::new(),
            from_catalog: false,
        }
    }

    fn from_report(report: EndpointCapabilityReport) -> Self {
        if !report.resolved {
            let code = report
                .error
                .unwrap_or(StableErrorCode::ProviderIncompatible);
            return Self {
                warnings: report.warnings,
                from_catalog: report.from_catalog,
                ..Self::failure(code)
            };
        }
        Self {
            ok: true,
            classification: Some(report.capability_label().to_owned()),
            error_code: None,
            message: connection_success_message(&report).to_owned(),
            warnings: report.warnings,
            from_catalog: report.from_catalog,
        }
    }
}

/// Stable result code for a successful connection, framed as an experience (D7).
/// The UI owns the wording: it maps these codes to localized catalog text.
fn connection_success_message(report: &EndpointCapabilityReport) -> &'static str {
    if report.realtime_supported && !report.batch_supported {
        "connection-success-realtime-only"
    } else if report.realtime_supported && report.batch_supported {
        "connection-success-both"
    } else if report.sse_supported {
        "connection-success-sse"
    } else if report.batch_supported {
        "connection-success-batch"
    } else {
        "connection-success"
    }
}

/// Stable code for a connection/recognition failure. The UI maps this code (the
/// `StableErrorCode` debug name) to localized catalog text; the backend no longer
/// owns user-facing wording.
pub(crate) fn connection_message(code: StableErrorCode) -> String {
    format!("{code:?}")
}

/// Bounded active application context + title-context prompt delivery for a
/// session, surfaced only in developer-mode diagnostics. L1/L2 metadata only —
/// never page contents, selected text, document body, clipboard, raw audio,
/// transcript bodies, or API keys. The window title is bounded active context.
#[derive(Clone, Debug, Default, Serialize)]
pub struct ActiveContextDiagnostics {
    pub platform: String,
    pub app_name: Option<String>,
    pub app_identity: Option<String>,
    pub pid: Option<u32>,
    /// Bounded foreground window title (may contain sensitive strings; governed
    /// by the active-title sharing setting before any provider send).
    pub window_title: Option<String>,
    pub focused_role: Option<String>,
    pub focused_subrole: Option<String>,
    pub capture_status: String,
    pub fallback_reason: Option<String>,
    pub target_is_nyvox: bool,
    pub recognition_path: String,
    pub realtime_shape: Option<String>,
    pub model: String,
    pub context_prompt_supported: bool,
    pub context_prompt_sent: bool,
    /// The exact title fragment sent to the provider, when one was sent.
    pub context_prompt_text: Option<String>,
    pub context_omission_reason: Option<String>,
}

impl ActiveContextDiagnostics {
    /// Build the diagnostics bundle from the captured snapshot + delivery decision.
    pub fn from_capture(
        context: &nyvox_core::context::ActiveApplicationContext,
        delivery: &nyvox_core::context::PromptContextDelivery,
        recognition_path: &str,
        realtime_shape: Option<&str>,
        model: &str,
    ) -> Self {
        Self {
            platform: context.platform.clone(),
            app_name: context.app_name.clone(),
            app_identity: context.app_identity.clone(),
            pid: context.pid,
            window_title: context.current_title.clone(),
            focused_role: context.focused.role.clone(),
            focused_subrole: context.focused.subrole.clone(),
            capture_status: context.status.code().to_owned(),
            fallback_reason: context.fallback_reason.map(|r| r.code().to_owned()),
            target_is_nyvox: context.target_is_nyvox,
            recognition_path: recognition_path.to_owned(),
            realtime_shape: realtime_shape.map(str::to_owned),
            model: model.to_owned(),
            context_prompt_supported: delivery.supported,
            context_prompt_sent: delivery.sent,
            context_prompt_text: delivery.sent_fragment.clone(),
            context_omission_reason: delivery.omission_reason.map(|r| r.code().to_owned()),
        }
    }
}

/// Payload broadcast to the HUD window as the `session-event` Tauri event.
/// The capture runtime produces these via [`dispatch_session_event`]; DEV HUD
/// fixtures and command seams also use the same payload shape.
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
    /// Dev-only bounded active context + prompt-delivery metadata. Attached to
    /// non-audio-level events; `None` on the HUD wire for normal use.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_context: Option<ActiveContextDiagnostics>,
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

#[derive(Clone, Debug, Default)]
struct HotkeyStatusState {
    failure: Option<String>,
    diagnostics: hotkey::HotkeyDiagnostics,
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

    fn failure_message(&self) -> Option<String> {
        self.0.lock().ok().and_then(|state| state.failure.clone())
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
    /// True while the background warm maintainer thread is alive; ensures at most
    /// one maintainer runs no matter how many proactive triggers fire.
    maintainer_running: Arc<AtomicBool>,
}

#[derive(Default)]
struct SessionEventSequence(AtomicU64);

impl SessionEventSequence {
    fn next(&self) -> u64 {
        self.0.fetch_add(1, Ordering::SeqCst) + 1
    }
}

#[derive(Default)]
struct LocalDiagnosticsState(Mutex<LocalDiagnosticsBuffer>);

#[derive(Default)]
struct LocalDiagnosticsBuffer {
    events: VecDeque<UiLocalSessionDiagnosticEvent>,
}

const LOCAL_DIAGNOSTICS_EVENT_LIMIT: usize = 80;

impl LocalDiagnosticsState {
    fn record_session_event(&self, payload: &SessionEventPayload) {
        if payload.kind == "audio-level" {
            return;
        }
        let event = UiLocalSessionDiagnosticEvent {
            sequence: payload.sequence,
            kind: payload.kind.clone(),
            hud_state: payload.hud_state.clone(),
            text_present: payload.text.as_ref().is_some_and(|text| !text.is_empty()),
            // Dev-only: this recorder only runs when developer_mode is on.
            text: payload.text.clone(),
            error_code: payload.error_code.clone(),
            message: payload.message.clone(),
            endpoint_host: payload.endpoint_host.clone(),
            dropped_audio_level_events: payload.dropped_audio_level_events,
            active_context: payload.active_context.clone(),
        };
        if let Ok(mut buffer) = self.0.lock() {
            if buffer.events.len() >= LOCAL_DIAGNOSTICS_EVENT_LIMIT {
                buffer.events.pop_front();
            }
            buffer.events.push_back(event);
        }
    }

    fn snapshot(&self) -> Vec<UiLocalSessionDiagnosticEvent> {
        self.0
            .lock()
            .map(|buffer| buffer.events.iter().cloned().collect())
            .unwrap_or_default()
    }

    fn clear(&self) {
        if let Ok(mut buffer) = self.0.lock() {
            buffer.events.clear();
        }
    }
}

impl Default for RealtimeWarmState {
    fn default() -> Self {
        Self {
            inner: Arc::new(Mutex::new(None)),
            maintainer_running: Arc::new(AtomicBool::new(false)),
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

    /// Cheap peek (no I/O) used by the maintainer's poll: true while a warm session
    /// is held and not past its refresh TTL.
    fn has_unexpired(&self) -> bool {
        self.inner
            .lock()
            .ok()
            .and_then(|inner| {
                inner
                    .as_ref()
                    .map(|warmed| warmed.expires_at > Instant::now())
            })
            .unwrap_or(false)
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

/// Realtime is the path the next utterance would actually use: a fresh profile
/// proves realtime AND the user's preference selects it (mirrors the path choice
/// in `capture::Worker::begin_recording`). Warming only makes sense in this case.
fn realtime_is_active_path(settings: &VoiceInputSettings) -> bool {
    let profile = settings.fresh_profile();
    profile.is_known() && profile.prefers_realtime(settings.path_preference)
}

fn realtime_warming_enabled(settings: &VoiceInputSettings) -> bool {
    settings.remote_disclosure_acknowledged && realtime_is_active_path(settings)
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
    let taken = app
        .try_state::<RealtimeWarmState>()
        .and_then(|state| state.take_matching(&signature));
    // The warm session is now consumed; ensure the maintainer is alive to re-warm
    // for the next utterance (no-op if it is already running).
    ensure_realtime_warm(app);
    taken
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

fn path_preference_label(settings: &VoiceInputSettings) -> &'static str {
    settings.path_preference.as_str()
}

fn to_ui_settings_with_app(app: Option<&AppHandle>, settings: VoiceInputSettings) -> UiSettings {
    let profile = UiEndpointProfile::from_settings(&settings);
    let launch_at_login = app
        .and_then(|app| platform::launch_at_login_enabled(app).ok())
        .unwrap_or(settings.launch_at_login);
    let listening_paused = app
        .and_then(|app| {
            app.try_state::<DesktopIntegrationState>()
                .map(|state| state.listening_paused())
        })
        .unwrap_or(false);
    UiSettings {
        activation_mode: activation_label(&settings),
        locale: settings.locale.clone(),
        theme: settings.theme.clone(),
        hotkey: settings.hotkey.clone(),
        hotkey_binding: settings.hotkey_binding.normalized.clone(),
        hotkey_binding_label: platform::display_hotkey_label(&settings.hotkey_binding.normalized),
        hotkey_label_style: platform::hotkey_label_style(),
        hotkey_backend_preference: settings.hotkey_binding.backend_label(),
        hotkey_capture_strategy: hotkey::capture_strategy(),
        endpoint_host: nyvox_core::diagnostics::sanitize_endpoint_host(&settings.endpoint_base_url),
        language_profile: language_profile(&settings),
        partial_transcripts: settings.partial_transcripts,
        output_mode: output_mode_label(&settings),
        launch_at_login,
        listening_paused,
        desktop_integration_available: platform::desktop_integration_available(),
        onboarding_complete: settings.onboarding_complete,
        remote_disclosure_acknowledged: settings.remote_disclosure_acknowledged,
        raw_audio_retention: "off",
        developer_mode: settings.developer_mode,
        output_script: match settings.output_script {
            nyvox_core::post_processing::OutputScript::Off => "off",
            nyvox_core::post_processing::OutputScript::Traditional => "traditional",
            nyvox_core::post_processing::OutputScript::Simplified => "simplified",
        },
        auto_spacing: settings.auto_spacing,
        punctuation_width: match settings.punctuation_width {
            nyvox_core::post_processing::PunctuationWidth::Off => "off",
            nyvox_core::post_processing::PunctuationWidth::FullWidth => "full-width",
        },
        share_active_window_title: settings.share_active_window_title,
        path_preference: path_preference_label(&settings),
        custom_endpoint: settings.custom_endpoint,
        fallback_model: settings.fallback_model.clone(),
        profile,
        prompt: settings.prompt.clone(),
        endpoint_base_url: settings.endpoint_base_url,
        model: settings.model,
        platform: platform::platform_label(),
        credential_store_label: platform::credential_store_label(),
    }
}

fn to_ui_settings(settings: VoiceInputSettings) -> UiSettings {
    to_ui_settings_with_app(None, settings)
}

// ---------------------------------------------------------------------------
// Settings-window commands
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_voice_input_settings(app: AppHandle) -> UiSettings {
    to_ui_settings_with_app(Some(&app), load_settings(&app))
}

/// Honest optimized-streaming status derived from the persisted profile and the
/// path preference rather than a static placeholder.
fn optimized_streaming_status(
    settings: &VoiceInputSettings,
    credential_present: bool,
    profile: &EndpointProfile,
) -> &'static str {
    if !credential_present
        || settings.endpoint_base_url.trim().is_empty()
        || settings.model.trim().is_empty()
    {
        return "blocked";
    }
    if !profile.is_known() {
        return "not_resolved";
    }
    if profile.prefers_realtime(settings.path_preference) {
        "verified_realtime"
    } else if profile.sse_supported {
        "batch+sse"
    } else if profile.batch_supported {
        "batch-only"
    } else {
        "not_resolved"
    }
}

/// Map the persisted profile to the diagnostics `ProviderCapability` summary.
/// Diagnostics label for the upload encoder the runtime would select for the
/// current profile. Mirrors [`build_engine_config`]: Ogg/Opus only when a fresh
/// profile proves the endpoint accepts it, WAV otherwise.
fn selected_upload_encoder_label(profile: &EndpointProfile) -> &'static str {
    if profile.opus_upload_supported {
        "ogg-opus"
    } else {
        "wav-pcm16"
    }
}

fn profile_to_provider_capability(profile: &EndpointProfile) -> ProviderCapability {
    if !profile.is_known() {
        ProviderCapability::Unknown
    } else if profile.realtime_supported {
        ProviderCapability::Realtime
    } else if profile.sse_supported {
        ProviderCapability::BatchSse
    } else if profile.batch_supported {
        ProviderCapability::BatchOnly
    } else {
        ProviderCapability::Unknown
    }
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
    let profile = settings.fresh_profile();
    let snapshot = build_diagnostics_snapshot(
        &readiness,
        &settings,
        credential.as_ref(),
        profile_to_provider_capability(&profile),
        None,
        None,
        network,
    );
    let native_insertion = platform::windows_native_insertion_diagnostics();
    let hotkey_diagnostics = app
        .try_state::<HotkeyStatus>()
        .map(|status| status.diagnostics())
        .unwrap_or_default();
    let desktop_state = app.try_state::<DesktopIntegrationState>();
    let launch_at_login_state = platform::launch_at_login_enabled(&app);
    let local_session_events = if settings.developer_mode {
        app.try_state::<LocalDiagnosticsState>()
            .map(|state| state.snapshot())
            .unwrap_or_default()
    } else {
        if let Some(state) = app.try_state::<LocalDiagnosticsState>() {
            state.clear();
        }
        Vec::new()
    };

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
        provider_capability: profile.capability_label(),
        profile_stale: !settings.profile_is_fresh(),
        profile: UiEndpointProfile::from_settings(&settings),
        path_preference: path_preference_label(&settings),
        optimized_streaming_status: optimized_streaming_status(
            &settings,
            snapshot.provider.credential_present,
            &profile,
        ),
        realtime_endpoint_host: OpenAiCompatibleConfig {
            base_url: settings.endpoint_base_url.clone(),
            ..OpenAiCompatibleConfig::default()
        }
        .realtime_url()
        .map(|url| nyvox_core::diagnostics::sanitize_endpoint_host(&url))
        .unwrap_or_default(),
        model: settings.model.clone(),
        fallback_model: settings.fallback_model.clone(),
        selected_upload_encoder: selected_upload_encoder_label(&profile),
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
        menu_bar_available: desktop_state
            .as_ref()
            .map(|state| state.menu_bar_available())
            .unwrap_or(false),
        launch_at_login_enabled: launch_at_login_state.unwrap_or(false),
        launch_at_login_remediation: if platform::launch_at_login_enabled(&app).is_ok() {
            "none"
        } else {
            "autostart-unavailable"
        },
        listening_paused: desktop_state
            .as_ref()
            .map(|state| state.listening_paused())
            .unwrap_or(false),
        desktop_integration_available: platform::desktop_integration_available(),
        native_insertion_diagnostics_available: platform::native_insertion_diagnostics_available(),
        insertion_path_diagnostics_available: platform::insertion_path_diagnostics_available(),
        insertion_path: platform::last_insertion_path(),
        insertion_status: platform::last_insertion_status(),
        insertion_error_code: platform::last_insertion_error_code(),
        insertion_clipboard_snapshots_saved: platform::clipboard_diagnostics().snapshots_saved,
        insertion_clipboard_restores_completed: platform::clipboard_diagnostics()
            .restores_completed,
        local_session_events,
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
    // Disclosure just acknowledged: warming may now be permitted.
    ensure_realtime_warm(&app);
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
fn set_launch_at_login(app: AppHandle, enabled: bool) -> Result<UiSettings, String> {
    platform::set_launch_at_login(&app, enabled)?;
    let confirmed = platform::launch_at_login_enabled(&app)?;
    if let Some(state) = app.try_state::<DesktopIntegrationState>() {
        state.update_start_at_login_item(confirmed);
    }
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    settings.launch_at_login = confirmed;
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    Ok(to_ui_settings_with_app(Some(&app), settings))
}

#[tauri::command]
fn set_listening_paused(app: AppHandle, paused: bool) -> Result<UiSettings, String> {
    if let Some(state) = app.try_state::<DesktopIntegrationState>() {
        state.set_listening_paused(paused);
        state.update_tray_tooltip();
        state.update_pause_item();
    }
    let store = settings_store(&app);
    let settings = store.load().map(|r| r.settings).unwrap_or_default();
    if paused {
        if let Some(channel) = app
            .try_state::<CaptureChannel>()
            .and_then(|channel| channel.sender())
        {
            let _ = channel.send(capture::CaptureCommand::Cancel);
        }
    }
    Ok(to_ui_settings_with_app(Some(&app), settings))
}

#[tauri::command]
fn open_settings_window(app: AppHandle) {
    show_settings_window(&app);
}

#[tauri::command]
fn save_recognition_settings(
    app: AppHandle,
    endpoint_base_url: String,
    model: String,
    custom_endpoint: Option<bool>,
) -> Result<UiSettings, String> {
    let endpoint = endpoint_base_url.trim();
    let model = model.trim();
    if endpoint.is_empty() {
        return Err("endpoint-empty".to_owned());
    }
    if model.is_empty() {
        return Err("model-empty".to_owned());
    }
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    let endpoint_or_model_changed =
        settings.endpoint_base_url != endpoint || settings.model != model;
    settings.endpoint_base_url = endpoint.to_owned();
    settings.model = model.to_owned();
    if let Some(custom) = custom_endpoint {
        settings.custom_endpoint = custom;
    }
    if endpoint_or_model_changed {
        clear_realtime_warm(&app);
        // Endpoint or model changed → the persisted profile is stale; clear it so
        // the next connect re-resolves before driving a session.
        settings.profile = EndpointProfile::unknown();
    }
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    // Re-evaluate warming: an endpoint/model change invalidates the profile (warming
    // turns off until re-verified); an unchanged config keeps it warm.
    ensure_realtime_warm(&app);
    Ok(to_ui_settings(settings))
}

/// Persist the experience path preference (robust / realtime). Only acted on by
/// the runtime when the profile proves more than one path.
#[tauri::command]
fn save_path_preference(app: AppHandle, preference: String) -> Result<UiSettings, String> {
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    settings.path_preference = match preference.as_str() {
        "robust" => PathPreference::Robust,
        "realtime" => PathPreference::Realtime,
        _ => return Err("unknown-path-preference".to_owned()),
    };
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    // The active path may have changed: drop any held warm session and re-evaluate
    // (start warming when realtime is now active, stop it when it is not).
    clear_realtime_warm(&app);
    ensure_realtime_warm(&app);
    Ok(to_ui_settings(settings))
}

/// Persist the batch-fallback model used when the primary model is realtime-only.
#[tauri::command]
fn save_fallback_model(app: AppHandle, model: String) -> Result<UiSettings, String> {
    let trimmed = model.trim();
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    settings.fallback_model = if trimmed.is_empty() {
        DEFAULT_FALLBACK_MODEL.to_owned()
    } else {
        trimmed.to_owned()
    };
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    Ok(to_ui_settings(settings))
}

#[tauri::command]
fn save_hotkey_binding(app: AppHandle, binding: String) -> Result<UiSettings, String> {
    let parsed = hotkey::parse_binding(&binding)?;
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    if let Err(error) = register_hotkey_candidate(&app, &parsed) {
        register_hotkey(&app);
        return Err(error);
    }

    settings.hotkey = parsed.normalized.clone();
    settings.hotkey_binding = parsed;
    if let Err(error) = store.save(&settings) {
        register_hotkey(&app);
        return Err(format!("{error:?}"));
    }
    Ok(to_ui_settings_with_app(Some(&app), settings))
}

fn register_hotkey_candidate(
    app: &AppHandle,
    binding: &nyvox_core::settings::HotkeyBinding,
) -> Result<hotkey::HotkeyDiagnostics, String> {
    let channel = app
        .try_state::<CaptureChannel>()
        .and_then(|channel| channel.sender())
        .ok_or_else(|| "hotkey-service-unavailable".to_owned())?;
    let diagnostics = hotkey::register_activation_hotkey(app, binding, channel);
    if let Some(failure) = app
        .try_state::<HotkeyStatus>()
        .and_then(|status| status.failure_message())
    {
        return Err(failure);
    }
    if !diagnostics.registered {
        return Err("hotkey-registration-failed".to_owned());
    }
    if diagnostics.fallback_active || diagnostics.active_binding != binding.normalized {
        return Err("hotkey-unregisterable".to_owned());
    }
    Ok(diagnostics)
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

/// Validate a captured candidate without registering or saving it, so the UI can
/// show the normalized label or the localized reason the instant capture ends.
#[tauri::command]
fn validate_hotkey_binding(binding: String) -> HotkeyValidation {
    match hotkey::parse_binding(&binding) {
        Ok(parsed) => HotkeyValidation {
            ok: true,
            label: Some(platform::display_hotkey_label(&parsed.normalized)),
            normalized: Some(parsed.normalized),
            error: None,
        },
        Err(error) => HotkeyValidation {
            ok: false,
            normalized: None,
            label: None,
            error: Some(error),
        },
    }
}

#[tauri::command]
fn cancel_hotkey_capture(app: AppHandle) -> bool {
    let cancelled = hotkey::cancel_capture();
    register_hotkey(&app);
    cancelled
}

#[tauri::command]
fn start_hotkey_capture(app: AppHandle) -> Result<(), String> {
    let _ = app.global_shortcut().unregister_all();
    if let Some(runtime) = app.try_state::<hotkey::HotkeyRuntime>() {
        runtime.clear_activation();
    }
    Ok(())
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
        invalidate_profile(&app);
        return Ok(current_credential(&app).is_some());
    }
    clear_realtime_warm(&app);
    store_api_key(&app, trimmed).map_err(|_| "credential-store-write-failed".to_owned())?;
    invalidate_profile(&app);
    Ok(true)
}

#[tauri::command]
fn delete_api_key(app: AppHandle) -> Result<(), String> {
    clear_api_key(&app);
    clear_realtime_warm(&app);
    invalidate_profile(&app);
    Ok(())
}

/// Persist the activation mode (push-to-talk / toggle).
#[tauri::command]
fn save_activation_mode(app: AppHandle, mode: String) -> Result<UiSettings, String> {
    use nyvox_core::settings::ActivationMode;
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    settings.activation_mode = match mode.as_str() {
        "toggle" => ActivationMode::Toggle,
        "push-to-talk" => ActivationMode::PushToTalk,
        _ => return Err("unknown-activation-mode".to_owned()),
    };
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    Ok(to_ui_settings(settings))
}

/// Persist the UI display locale. "system" follows the OS locale (resolved in the
/// UI); otherwise a supported tag. Returns a stable code on an unsupported value.
#[tauri::command]
fn save_locale(app: AppHandle, locale: String) -> Result<UiSettings, String> {
    let valid =
        locale == "system" || nyvox_core::settings::SUPPORTED_LOCALES.contains(&locale.as_str());
    if !valid {
        return Err(format!("unsupported-locale:{locale}"));
    }
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    settings.locale = locale;
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    if let Some(state) = app.try_state::<DesktopIntegrationState>() {
        state.relabel(tray_labels(resolve_native_locale(&settings.locale)));
    }
    Ok(to_ui_settings_with_app(Some(&app), settings))
}

/// Payload broadcast to all Nyvox windows when the appearance theme changes.
/// `effective` is a backend best-effort hint; each window re-derives the live
/// effective theme from its own `prefers-color-scheme` (decision 2/7).
#[derive(Clone, Serialize)]
struct ThemeChangedPayload {
    preference: String,
    effective: &'static str,
    revision: u64,
}

/// Best-effort effective (light/dark) for the given preference. Explicit values
/// pass through; "system" reads a window's reported OS theme (default dark).
fn resolve_effective_theme(app: &AppHandle, preference: &str) -> &'static str {
    match preference {
        "light" => "light",
        "dark" => "dark",
        _ => {
            let os_light = app
                .get_webview_window(MAIN_LABEL)
                .or_else(|| app.get_webview_window(HUD_LABEL))
                .and_then(|w| w.theme().ok())
                .map(|t| matches!(t, tauri::Theme::Light))
                .unwrap_or(false);
            if os_light {
                "light"
            } else {
                "dark"
            }
        }
    }
}

/// Persist the appearance theme preference ("system" | "light" | "dark"). This
/// is a non-secret UI preference stored in settings.json — never the credential
/// store / Keychain. Broadcasts `theme-changed` only AFTER a successful save so a
/// failed persist never leaves windows showing an unstored theme (decision 3).
#[tauri::command]
fn save_theme(app: AppHandle, theme: String) -> Result<UiSettings, String> {
    if !nyvox_core::settings::SUPPORTED_THEMES.contains(&theme.as_str()) {
        return Err(format!("unsupported-theme:{theme}"));
    }
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    settings.theme = theme.clone();
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    let revision = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let _ = app.emit(
        "theme-changed",
        ThemeChangedPayload {
            effective: resolve_effective_theme(&app, &theme),
            preference: theme,
            revision,
        },
    );
    Ok(to_ui_settings_with_app(Some(&app), settings))
}

#[tauri::command]
fn save_output_script(app: AppHandle, value: String) -> Result<UiSettings, String> {
    let parsed = match value.as_str() {
        "off" => nyvox_core::post_processing::OutputScript::Off,
        "traditional" => nyvox_core::post_processing::OutputScript::Traditional,
        "simplified" => nyvox_core::post_processing::OutputScript::Simplified,
        other => return Err(format!("unsupported-output-script:{other}")),
    };
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    settings.output_script = parsed;
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    Ok(to_ui_settings_with_app(Some(&app), settings))
}

#[tauri::command]
fn save_auto_spacing(app: AppHandle, enabled: bool) -> Result<UiSettings, String> {
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    settings.auto_spacing = enabled;
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    Ok(to_ui_settings_with_app(Some(&app), settings))
}

/// Persist the opt-in active-window-title sharing setting. When off, window
/// titles are never sent to the provider (local diagnostics may still show them).
#[tauri::command]
fn save_share_active_window_title(app: AppHandle, enabled: bool) -> Result<UiSettings, String> {
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    settings.share_active_window_title = enabled;
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    Ok(to_ui_settings_with_app(Some(&app), settings))
}

#[tauri::command]
fn save_punctuation_width(app: AppHandle, value: String) -> Result<UiSettings, String> {
    let parsed = match value.as_str() {
        "off" => nyvox_core::post_processing::PunctuationWidth::Off,
        "full-width" => nyvox_core::post_processing::PunctuationWidth::FullWidth,
        other => return Err(format!("unsupported-punctuation-width:{other}")),
    };
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    settings.punctuation_width = parsed;
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    Ok(to_ui_settings_with_app(Some(&app), settings))
}

/// Persist the free-text recognition prompt.
#[tauri::command]
fn save_recognition_prompt(app: AppHandle, prompt: String) -> Result<UiSettings, String> {
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    settings.prompt = prompt;
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    Ok(to_ui_settings(settings))
}

/// Toggle developer mode (reveals advanced diagnostics / debug UI).
#[tauri::command]
fn set_developer_mode(app: AppHandle, enabled: bool) -> Result<UiSettings, String> {
    let store = settings_store(&app);
    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
    settings.developer_mode = enabled;
    store.save(&settings).map_err(|e| format!("{e:?}"))?;
    if !enabled {
        if let Some(state) = app.try_state::<LocalDiagnosticsState>() {
            state.clear();
        }
    }
    Ok(to_ui_settings(settings))
}

/// Assemble the engine config from settings + credential. Shared by the
/// connection test and the recognition runtime so both use identical request
/// assembly (endpoint derivation, auth, language).
pub(crate) fn build_engine_config(
    settings: &VoiceInputSettings,
    credential: &ApiKeyCredential,
) -> OpenAiCompatibleConfig {
    // Prefer Ogg/Opus uploads only when a fresh profile proves the endpoint
    // accepts them (OpenAI default); unknown/stale/custom endpoints stay on the
    // verified WAV encoder. Any Opus init/encode error falls back to WAV
    // per-upload inside the engine, so this choice never hard-fails a session.
    let upload_encoder = if settings.fresh_profile().opus_upload_supported {
        UploadEncoderKind::OggOpus
    } else {
        UploadEncoderKind::WavPcm16
    };
    OpenAiCompatibleConfig {
        base_url: settings.endpoint_base_url.clone(),
        api_key: Some(credential.value.clone()),
        model: settings.model.clone(),
        language: settings.language,
        upload_encoder,
        ..OpenAiCompatibleConfig::default()
    }
}

fn build_connection_probe_config(
    settings: &VoiceInputSettings,
    credential: &ApiKeyCredential,
) -> OpenAiCompatibleConfig {
    OpenAiCompatibleConfig {
        timeout: CONNECTION_PROBE_TIMEOUT,
        ..build_engine_config(settings, credential)
    }
}

/// Discover the configured endpoint's model ids via `GET /v1/models`. One call
/// that doubles as the API-key auth check, reachability check, and discovery.
/// Returns ids intersected with the catalog (annotated) plus unknown ids as
/// plain selectable entries. Operates on the *saved* settings + credential, so
/// the UI persists the key/endpoint first.
#[tauri::command]
async fn discover_models(app: AppHandle) -> DiscoverModelsResult {
    let settings = load_settings(&app);
    if settings.endpoint_base_url.trim().is_empty() {
        return discover_failure(StableErrorCode::ConfigurationMissing);
    }
    let Some(credential) = current_credential(&app) else {
        return discover_failure(StableErrorCode::CredentialMissing);
    };

    let settings_for_probe = settings.clone();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let config = build_connection_probe_config(&settings_for_probe, &credential);
        let _ = tx.send(OpenAiCompatibleEngine::new(config).map(|engine| engine.discover_models()));
    });
    let discovery = rx.recv_timeout(CONNECTION_COMMAND_TIMEOUT);

    let ids = match discovery {
        Ok(Ok(Ok(ids))) => ids,
        Ok(Ok(Err(code))) => {
            // Auth/quota failures are real failures; an unreachable /v1/models
            // (e.g. a proxy without it) falls back to free-text entry.
            if matches!(
                code,
                StableErrorCode::ProviderAuthFailed | StableErrorCode::ProviderQuotaExhausted
            ) {
                return discover_failure(code);
            }
            return DiscoverModelsResult {
                ok: false,
                error_code: Some(format!("{code:?}")),
                message: connection_message(code).to_owned(),
                discovery_unavailable: true,
                models: Vec::new(),
                default_model: None,
            };
        }
        Ok(Err(code)) => return discover_failure(code),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            return discover_failure(StableErrorCode::RecognitionTimeout)
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => return discover_failure(StableErrorCode::Internal),
    };

    let models = build_model_choices(&ids);
    let default_model = models
        .iter()
        .find(|choice| choice.recommended)
        .or_else(|| models.iter().find(|choice| choice.in_catalog))
        .map(|choice| choice.id.clone());
    DiscoverModelsResult {
        ok: true,
        error_code: None,
        message: "connection-models-loaded".to_owned(),
        discovery_unavailable: false,
        models,
        default_model,
    }
}

/// Build the selectable model list: discovered ids ∩ catalog (annotated) plus
/// discovered unknown ids as plain entries.
// OpenAI's `/v1/models` lists every model the account can access (chat,
// embeddings, image, …). The recognition dropdown only ever offers the
// transcription/realtime models we have a catalog entry for, so unrelated ids
// are filtered out here. Unknown models reach the system only via custom
// endpoints, which use manual model entry rather than this dropdown.
fn build_model_choices(discovered: &[String]) -> Vec<ModelChoice> {
    discovered
        .iter()
        .filter_map(|id| {
            let entry = catalog_lookup(id)?;
            Some(ModelChoice {
                id: id.clone(),
                in_catalog: true,
                recommended: entry.recommended_default,
                speed_hint: entry.speed_hint.to_owned(),
                streaming_hint: entry.streaming_hint.to_owned(),
                batch_supported: entry.batch_supported,
                sse_supported: entry.sse_supported,
                realtime_supported: entry.realtime_supported,
                realtime_only: entry.realtime_supported && !entry.batch_supported,
            })
        })
        .collect()
}

fn discover_failure(code: StableErrorCode) -> DiscoverModelsResult {
    DiscoverModelsResult {
        ok: false,
        error_code: Some(format!("{code:?}")),
        message: connection_message(code).to_owned(),
        discovery_unavailable: false,
        models: Vec::new(),
        default_model: None,
    }
}

/// Resolve the configured endpoint/model's capability and persist the profile.
/// Two-layer resolution: a catalog model id resolves from the catalog with zero
/// probe; an unknown id is resolved by a behavioral probe. Returns a
/// plain-language result. Runs on a blocking task so the UI stays responsive.
#[tauri::command]
async fn resolve_recognition_connection(app: AppHandle) -> ConnectionTestResult {
    let settings = load_settings(&app);
    if settings.endpoint_base_url.trim().is_empty() || settings.model.trim().is_empty() {
        return ConnectionTestResult::failure(StableErrorCode::ConfigurationMissing);
    }
    // Catalog models resolve with zero probe and need no credential to classify;
    // only the behavioral probe requires a key. Still require a credential so the
    // result reflects a usable, authenticated setup.
    let Some(credential) = current_credential(&app) else {
        return ConnectionTestResult::failure(StableErrorCode::CredentialMissing);
    };

    let measured_endpoint = settings.endpoint_base_url.clone();
    let measured_model = settings.model.clone();
    let settings_for_probe = settings.clone();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let config = build_connection_probe_config(&settings_for_probe, &credential);
        let options = RecognitionOptions {
            language_preference: settings_for_probe.language,
            model: None,
            prompt: prompt_option(&settings_for_probe),
            context_title_prompt: None,
            partial_transcripts: true,
        };
        let _ = tx.send(OpenAiCompatibleEngine::new(config).map(|engine| engine.resolve_capabilities(&options)));
    });
    let probe = rx.recv_timeout(CONNECTION_COMMAND_TIMEOUT);

    let report = match probe {
        Ok(Ok(report)) => report,
        Ok(Err(code)) => return ConnectionTestResult::failure(code),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            return ConnectionTestResult::failure(StableErrorCode::RecognitionTimeout)
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            return ConnectionTestResult::failure(StableErrorCode::Internal)
        }
    };

    // The resolution is authoritative: persist the profile against the
    // endpoint/model it was measured against so the runtime reuses it.
    if report.resolved {
        persist_profile(&app, &report, measured_endpoint, measured_model);
    }
    ConnectionTestResult::from_report(report)
}

/// Consolidated connect flow: persist the API key (when provided) and the
/// endpoint/model, discover models (OpenAI path), then resolve capability and
/// persist the profile — all in one awaited call. The UI no longer orchestrates
/// save → discover → resolve itself, so it cannot get stuck mid-cascade; each
/// network step is bounded by the existing backend timeouts.
#[tauri::command]
async fn connect_recognition(
    app: AppHandle,
    endpoint_base_url: String,
    model: String,
    custom_endpoint: Option<bool>,
    api_key: Option<String>,
) -> Result<ConnectRecognitionResult, String> {
    // 1. Persist the key first when the user typed one (cleared from JS after).
    if let Some(key) = api_key {
        if !key.trim().is_empty() {
            save_api_key(app.clone(), key)?;
        }
    }
    // 2. Persist endpoint/model (validates non-empty; clears a stale profile).
    let custom = custom_endpoint.unwrap_or(false);
    save_recognition_settings(app.clone(), endpoint_base_url.clone(), model, custom_endpoint)?;

    // 3. Discover models on the OpenAI path; custom endpoints use manual entry.
    let mut models = Vec::new();
    let mut discovery_unavailable = false;
    if !custom {
        let discovery = discover_models(app.clone()).await;
        discovery_unavailable = discovery.discovery_unavailable;
        if discovery.ok {
            models = discovery.models;
            // Don't resolve a profile for a model the account can't use: if the
            // saved model isn't offered, switch to the recommended one first.
            if let Some(default_model) = discovery.default_model {
                let saved = load_settings(&app).model;
                if !models.iter().any(|m| m.id == saved) {
                    save_recognition_settings(
                        app.clone(),
                        endpoint_base_url.clone(),
                        default_model,
                        custom_endpoint,
                    )?;
                }
            }
        } else if !discovery.discovery_unavailable {
            // A hard discovery failure (auth / quota) is the connection result.
            return Ok(ConnectRecognitionResult {
                settings: to_ui_settings_with_app(Some(&app), load_settings(&app)),
                models,
                discovery_unavailable,
                connection: ConnectionTestResult {
                    ok: false,
                    classification: None,
                    error_code: discovery.error_code,
                    message: discovery.message,
                    warnings: Vec::new(),
                    from_catalog: false,
                },
            });
        }
    }

    // 4. Resolve capability + persist the profile, then return the fresh state.
    let connection = resolve_recognition_connection(app.clone()).await;
    Ok(ConnectRecognitionResult {
        settings: to_ui_settings_with_app(Some(&app), load_settings(&app)),
        models,
        discovery_unavailable,
        connection,
    })
}

/// Non-empty trimmed prompt, or None so the provider receives no prompt.
fn prompt_option(settings: &VoiceInputSettings) -> Option<String> {
    let trimmed = settings.prompt.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// Persist the resolved profile together with the endpoint/model it was measured
/// against.
fn persist_profile(
    app: &AppHandle,
    report: &EndpointCapabilityReport,
    endpoint: String,
    model: String,
) {
    let store = settings_store(app);
    let Ok(mut settings) = store.load().map(|r| r.settings) else {
        return;
    };
    settings.profile = EndpointProfile {
        resolved: report.resolved,
        batch_supported: report.batch_supported,
        sse_supported: report.sse_supported,
        realtime_supported: report.realtime_supported,
        realtime_shape: report.realtime_shape,
        has_batch_fallback: report.has_batch_fallback,
        opus_upload_supported: report.opus_upload_supported,
        measured_endpoint: endpoint,
        measured_model: model,
    };
    let _ = store.save(&settings);
    // A freshly-measured profile may make realtime the active path; (re)evaluate
    // warming so the next utterance can be warm.
    ensure_realtime_warm(app);
}

/// Invalidate the persisted profile (e.g. on credential change) so the next
/// session does not act on a verdict measured under a different credential.
fn invalidate_profile(app: &AppHandle) {
    let store = settings_store(app);
    let Ok(mut settings) = store.load().map(|r| r.settings) else {
        return;
    };
    settings.profile = EndpointProfile::unknown();
    let _ = store.save(&settings);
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
            context_title_prompt: None,
            partial_transcripts: true,
        };
        let realtime_model = config.realtime_model(&recognition_options)?;
        let engine = OpenAiCompatibleEngine::new(config)?;
        // Drive the dev smoke test by the persisted shape when fresh; otherwise
        // let the engine try-all (unknown shape).
        let options = RealtimeRecognitionOptions::from_recognition_options(
            &recognition_options,
            settings_for_probe.fallback_model.clone(),
            realtime_model.clone(),
        )
        .with_realtime_shape(settings_for_probe.fresh_profile().realtime_shape);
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
            message: "realtime-verified".to_owned(),
        })
    })
    .await;

    match probe {
        Ok(Ok(result)) => {
            ensure_realtime_warm(&app);
            result
        }
        Ok(Err(code)) => realtime_test_failure(&settings, endpoint_host, code),
        Err(_) => realtime_test_failure(&settings, endpoint_host, StableErrorCode::Internal),
    }
}

/// Ensure a background maintainer is keeping the realtime path warm. Proactive
/// trigger called at app start, after warm-signature / active-path-affecting
/// settings or credential changes, after a realtime verification, and after a warm
/// session is consumed. Idempotent: at most one maintainer runs. When warming is
/// not enabled it clears any held warm session instead.
fn ensure_realtime_warm(app: &AppHandle) {
    // Cheap settings (file) check only — the credential (Keychain) is read by the
    // maintainer when it actually opens, not on this hot path.
    if !realtime_warming_enabled(&load_settings(app)) {
        clear_realtime_warm(app);
        return;
    }
    let Some(state) = app.try_state::<RealtimeWarmState>() else {
        return;
    };
    if state.maintainer_running.swap(true, Ordering::SeqCst) {
        return; // a maintainer is already running
    }
    let app = app.clone();
    std::thread::spawn(move || realtime_warm_maintainer(&app));
}

/// Open a warm realtime session: handshake + `session.update` only. It appends and
/// commits **no** audio and creates no response, so an idle warm session is
/// cost-free (transcription billing is by audio duration; connections are free).
fn open_warm_realtime_session(
    settings: &VoiceInputSettings,
    credential: &ApiKeyCredential,
) -> Option<Box<dyn RealtimeTranscriptionSession + Send>> {
    let config = build_engine_config(settings, credential);
    let recognition_options = RecognitionOptions {
        language_preference: settings.language,
        model: None,
        prompt: None,
        context_title_prompt: None,
        partial_transcripts: true,
    };
    let realtime_model = config.realtime_model(&recognition_options).ok()?;
    let engine = OpenAiCompatibleEngine::new(config).ok()?;
    let realtime_shape = settings.fresh_profile().realtime_shape;
    let options = RealtimeRecognitionOptions::from_recognition_options(
        &recognition_options,
        settings.fallback_model.clone(),
        realtime_model,
    )
    .with_realtime_shape(realtime_shape);
    engine.open_realtime_session(&options).ok()
}

/// Background maintainer that keeps one warm realtime session available while
/// realtime is the active path and the prerequisites hold. While a fresh session
/// is held it only peeks state (no settings/credential I/O); once the session is
/// consumed or reaches its refresh TTL it re-opens (refresh before the provider
/// session limit). It stops — closing any held session — when warming is no longer
/// enabled (disclosure revoked, realtime no longer the active path) or the
/// credential is gone. Signature changes (endpoint/model/language/credential) clear
/// the held session via their settings handlers, prompting a re-open here.
fn realtime_warm_maintainer(app: &AppHandle) {
    let running = match app.try_state::<RealtimeWarmState>() {
        Some(state) => Arc::clone(&state.maintainer_running),
        None => return,
    };
    loop {
        let holds_fresh = app
            .try_state::<RealtimeWarmState>()
            .map(|state| state.has_unexpired())
            .unwrap_or(false);
        if holds_fresh {
            std::thread::sleep(REALTIME_WARM_POLL);
            continue;
        }

        // Need to (re)open or stop — read settings + credential only now.
        let settings = load_settings(app);
        if !realtime_warming_enabled(&settings) {
            clear_realtime_warm(app);
            break;
        }
        let Some(credential) = current_credential(app) else {
            clear_realtime_warm(app);
            break;
        };
        let signature = realtime_warm_signature(&settings, &credential);
        match open_warm_realtime_session(&settings, &credential) {
            Some(session) => {
                if let Some(state) = app.try_state::<RealtimeWarmState>() {
                    state.store(WarmedRealtimeSession {
                        signature,
                        expires_at: Instant::now() + REALTIME_WARM_SESSION_TTL,
                        session,
                    });
                }
            }
            None => {
                clear_realtime_warm(app);
                std::thread::sleep(REALTIME_WARM_RETRY_BACKOFF);
            }
        }
    }
    running.store(false, Ordering::SeqCst);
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

/// The monitor whose bounds contain the current cursor, so the HUD appears on the
/// screen the user is actually working on rather than the one it was created on
/// (which is why it previously stuck to the primary monitor).
fn monitor_under_cursor(app: &AppHandle) -> Option<tauri::Monitor> {
    let cursor = app.cursor_position().ok()?;
    app.available_monitors().ok()?.into_iter().find(|monitor| {
        let pos = monitor.position();
        let size = monitor.size();
        let right = pos.x as f64 + size.width as f64;
        let bottom = pos.y as f64 + size.height as f64;
        cursor.x >= pos.x as f64
            && cursor.x < right
            && cursor.y >= pos.y as f64
            && cursor.y < bottom
    })
}

fn position_hud(app: &AppHandle, target_height: f64) {
    let Some(window) = app.get_webview_window(HUD_LABEL) else {
        return;
    };
    let monitor = monitor_under_cursor(app)
        .or_else(|| window.current_monitor().ok().flatten())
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

/// macOS: convert the HUD window into a non-activating NSPanel so it floats over
/// other apps' full-screen Spaces (a plain NSWindow cannot).
#[cfg(target_os = "macos")]
fn configure_hud_panel(app: &AppHandle) {
    use tauri_nspanel::{CollectionBehavior, PanelLevel, StyleMask, WebviewWindowExt};
    let Some(window) = app.get_webview_window(HUD_LABEL) else {
        return;
    };
    let Ok(panel) = window.to_panel::<HudPanel>() else {
        return;
    };
    // Never activate Nyvox or take key focus from the user's active app.
    panel.set_style_mask(StyleMask::empty().nonactivating_panel().into());
    panel.set_level(PanelLevel::Floating.value());
    // Show on the active Space, including another app's full-screen Space.
    panel.set_collection_behavior(
        CollectionBehavior::new()
            .full_screen_auxiliary()
            .can_join_all_spaces()
            .stationary()
            .into(),
    );
}

/// Show the HUD without stealing focus: the NSPanel on macOS, the plain window
/// elsewhere (and as a fallback if the panel conversion ever fails).
///
/// On macOS the NSPanel must be touched on the main thread. This is called from
/// the capture worker thread, so the panel calls are marshaled there. (tauri's
/// own `WebviewWindow::show` already marshals internally, hence no crash before.)
fn hud_present(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        use tauri_nspanel::ManagerExt;
        let app = app.clone();
        let _ = app.clone().run_on_main_thread(move || {
            if let Ok(panel) = app.get_webview_panel(HUD_LABEL) {
                panel.show();
            } else if let Some(window) = app.get_webview_window(HUD_LABEL) {
                let _ = window.show();
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    if let Some(window) = app.get_webview_window(HUD_LABEL) {
        let _ = window.show();
    }
}

fn hud_dismiss(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        use tauri_nspanel::ManagerExt;
        let app = app.clone();
        let _ = app.clone().run_on_main_thread(move || {
            if let Ok(panel) = app.get_webview_panel(HUD_LABEL) {
                panel.hide();
            } else if let Some(window) = app.get_webview_window(HUD_LABEL) {
                let _ = window.hide();
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    if let Some(window) = app.get_webview_window(HUD_LABEL) {
        let _ = window.hide();
    }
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
    // Not focused on purpose: the HUD must not steal focus from the active app.
    hud_present(app);
}

fn hide_hud_window(app: &AppHandle) {
    app.state::<HudLifecycle>()
        .hide_gen
        .fetch_add(1, Ordering::SeqCst);
    hud_dismiss(app);
}

fn schedule_hide(app: &AppHandle, delay_ms: u64) {
    let holder = app.state::<HudLifecycle>().hide_gen.clone();
    let token = holder.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(delay_ms));
        if holder.load(Ordering::SeqCst) == token {
            hud_dismiss(&app);
        }
    });
}

#[derive(Clone, Copy)]
enum FeedbackSound {
    Start,
    Stop,
}

/// Play a short start/stop cue so the user knows when dictation is listening and
/// when it has stopped — without the HUD needing focus (the HUD never activates,
/// so a webview/WebAudio cue would be suppressed). Fire-and-forget on a detached
/// thread; the thread waits so no zombie child is left behind.
fn play_feedback(sound: FeedbackSound) {
    platform::play_feedback(match sound {
        FeedbackSound::Start => "start",
        FeedbackSound::Stop => "stop",
    });
}

/// Broadcast a session event to the HUD window and apply the show/hide rule.
/// This is the seam the capture/recognition runtime calls for each event.
pub fn dispatch_session_event(app: &AppHandle, mut payload: SessionEventPayload) {
    if let Some(sequence) = app.try_state::<SessionEventSequence>() {
        payload.sequence = sequence.next();
    }
    // Walkie-talkie style cue: a tick when capture starts, a pop when it stops
    // listening (entering recognition, or ending on silence). Only on real state
    // transitions, so frequent audio-level/partial events don't retrigger it.
    if payload.kind == "state-transition" {
        match payload.hud_state.as_str() {
            "recording" => play_feedback(FeedbackSound::Start),
            "recognizing" | "empty" => play_feedback(FeedbackSound::Stop),
            _ => {}
        }
    }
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
    record_local_session_diagnostics(app, &payload);
    let _ = app.emit_to(HUD_LABEL, "session-event", payload);
}

fn record_local_session_diagnostics(app: &AppHandle, payload: &SessionEventPayload) {
    if payload.kind == "audio-level" {
        return;
    }
    let enabled = load_settings(app).developer_mode;
    if let Some(state) = app.try_state::<LocalDiagnosticsState>() {
        if enabled {
            state.record_session_event(payload);
        } else {
            state.clear();
        }
    }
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
                    Some("session-inserted".to_owned()),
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
/// The capture runtime calls this with the OS-focused window so that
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

fn show_settings_window(app: &AppHandle) {
    platform::enter_foreground_presence(app);
    if let Some(window) = app.get_webview_window(MAIN_LABEL) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn quit_nyvox(app: &AppHandle) {
    clear_realtime_warm(app);
    let _ = app.global_shortcut().unregister_all();
    if let Some(runtime) = app.try_state::<hotkey::HotkeyRuntime>() {
        runtime.clear_activation();
    }
    hide_hud_window(app);
    app.exit(0);
}

fn create_menu_bar_status_item(app: &tauri::App) {
    let labels = tray_labels(resolve_native_locale(&load_settings(app.handle()).locale));
    let open = MenuItem::with_id(
        app,
        TRAY_MENU_OPEN_SETTINGS,
        labels.open_settings,
        true,
        None::<&str>,
    );
    let start_at_login = CheckMenuItem::with_id(
        app,
        TRAY_MENU_START_AT_LOGIN,
        labels.start_at_login,
        true,
        platform::launch_at_login_enabled(app.handle()).unwrap_or(false),
        None::<&str>,
    );
    let pause = CheckMenuItem::with_id(
        app,
        TRAY_MENU_PAUSE,
        labels.pause_listening,
        true,
        false,
        None::<&str>,
    );
    let quit = MenuItem::with_id(app, TRAY_MENU_QUIT, labels.quit, true, None::<&str>);
    let Ok((open, start_at_login, pause, quit)) = open
        .and_then(|open| start_at_login.map(|start_at_login| (open, start_at_login)))
        .and_then(|(open, start_at_login)| pause.map(|pause| (open, start_at_login, pause)))
        .and_then(|(open, start_at_login, pause)| {
            quit.map(|quit| (open, start_at_login, pause, quit))
        })
    else {
        return;
    };
    let Ok(menu) = Menu::with_items(app, &[&open, &start_at_login, &pause, &quit]) else {
        return;
    };
    let start_at_login_item = start_at_login.clone();
    let pause_item = pause.clone();
    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .show_menu_on_left_click(true)
        .tooltip(labels.tooltip_listening)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            TRAY_MENU_OPEN_SETTINGS => show_settings_window(app),
            TRAY_MENU_START_AT_LOGIN => {
                let next = !platform::launch_at_login_enabled(app).unwrap_or(false);
                if platform::set_launch_at_login(app, next).is_ok() {
                    let _ = start_at_login_item.set_checked(next);
                    let store = settings_store(app);
                    let mut settings = store.load().map(|r| r.settings).unwrap_or_default();
                    settings.launch_at_login = next;
                    let _ = store.save(&settings);
                } else if let Ok(current) = platform::launch_at_login_enabled(app) {
                    let _ = start_at_login_item.set_checked(current);
                }
            }
            TRAY_MENU_PAUSE => {
                let next = app
                    .try_state::<DesktopIntegrationState>()
                    .map(|state| !state.listening_paused())
                    .unwrap_or(false);
                let _ = set_listening_paused(app.clone(), next);
                let _ = pause_item.set_checked(next);
            }
            TRAY_MENU_QUIT => quit_nyvox(app),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone()).icon_as_template(true);
    }
    match builder.build(app) {
        Ok(tray) => {
            if let Some(state) = app.try_state::<DesktopIntegrationState>() {
                state.set_menu_items(
                    open.clone(),
                    start_at_login.clone(),
                    pause.clone(),
                    quit.clone(),
                    labels,
                );
                state.set_tray(tray);
            }
        }
        Err(error) => {
            eprintln!("[menu-bar] failed to create status item: {error}");
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use tauri_plugin_global_shortcut::ShortcutState;

    let builder = tauri::Builder::default().plugin(tauri_plugin_keyring::init());
    // macOS-only: register the NSPanel plugin so the HUD can become a panel.
    #[cfg(target_os = "macos")]
    let builder = builder.plugin(tauri_nspanel::init());
    builder
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![AUTOSTART_ARG]),
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if app
                        .try_state::<DesktopIntegrationState>()
                        .map(|state| state.listening_paused())
                        .unwrap_or(false)
                    {
                        return;
                    }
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
        .manage(DesktopIntegrationState::default())
        .manage(hotkey::HotkeyRuntime::default())
        .manage(RealtimeWarmState::default())
        .manage(SessionEventSequence::default())
        .manage(LocalDiagnosticsState::default())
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
            set_launch_at_login,
            set_listening_paused,
            open_settings_window,
            validate_hotkey_binding,
            start_hotkey_capture,
            cancel_hotkey_capture,
            save_hotkey_binding,
            reset_hotkey_binding,
            save_recognition_settings,
            save_path_preference,
            save_fallback_model,
            save_activation_mode,
            save_locale,
            save_theme,
            save_output_script,
            save_auto_spacing,
            save_punctuation_width,
            save_share_active_window_title,
            save_recognition_prompt,
            set_developer_mode,
            save_api_key,
            delete_api_key,
            discover_models,
            resolve_recognition_connection,
            connect_recognition,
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
                clear_realtime_warm(window.app_handle());
            }
            // Closing the settings window hides it instead of quitting; the
            // background listener and HUD stay alive. Quit is the app menu's job.
            if window.label() == MAIN_LABEL {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                    platform::enter_background_presence(window.app_handle());
                }
            }
        })
        .setup(|app| {
            let handle = app.handle().clone();
            // The HUD must float over other apps' full-screen Spaces (macOS) and
            // appear on whichever Space is active, not just the one it was created
            // on — so it joins all workspaces and stays on top.
            if let Some(hud) = handle.get_webview_window(HUD_LABEL) {
                let _ = hud.set_visible_on_all_workspaces(true);
                let _ = hud.set_always_on_top(true);
            }
            // macOS: convert the HUD into a non-activating NSPanel so it floats over
            // other apps' full-screen Spaces — a plain NSWindow cannot, even with
            // fullScreenAuxiliary and a raised window level.
            #[cfg(target_os = "macos")]
            configure_hud_panel(&handle);
            let sender = capture::start_capture_worker(&handle);
            app.manage(CaptureChannel(Mutex::new(sender)));
            let settings = load_settings(&handle);
            if let Some(state) = handle.try_state::<DesktopIntegrationState>() {
                state.set_listening_paused(false);
            }
            create_menu_bar_status_item(app);
            if std::env::args().any(|arg| arg == AUTOSTART_ARG) && settings.onboarding_complete {
                if let Some(main) = handle.get_webview_window(MAIN_LABEL) {
                    let _ = main.hide();
                }
                platform::enter_background_presence(&handle);
            }
            register_hotkey(&handle);
            // Warm the realtime path proactively at startup when it is the active
            // path and prerequisites hold, so the first utterance is usually warm.
            ensure_realtime_warm(&handle);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;
    use nyvox_core::settings::RealtimeShape;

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
    fn korean_native_locale_resolves() {
        assert_eq!(resolve_native_locale("ko"), "ko");
        assert_eq!(resolve_native_locale("ko-KR"), "ko");
        assert_eq!(resolve_native_locale("KO_kr"), "ko");
        // Other locales still resolve to their own branches / English fallback.
        assert_eq!(resolve_native_locale("ja-JP"), "ja");
        assert_eq!(resolve_native_locale("zh-HK"), "zh-TW");
        assert_eq!(resolve_native_locale("fr"), "en");
    }

    #[test]
    fn korean_tray_labels_are_localized_with_english_fallback() {
        let ko = tray_labels("ko");
        assert_eq!(ko.quit, "Nyvox 종료");
        assert_eq!(ko.open_settings, "설정 열기");
        // An unknown locale falls back to the English labels.
        let en = tray_labels("en");
        assert_eq!(tray_labels("xx").quit, en.quit);
        assert_eq!(tray_labels("xx").open_settings, en.open_settings);
    }

    #[test]
    fn save_locale_validation_accepts_korean_rejects_unknown() {
        // Mirrors the validity predicate used by `save_locale`: the sentinel or
        // a supported tag is accepted; OS variants (resolved elsewhere) and
        // corrupt values are rejected.
        let accepts =
            |loc: &str| loc == "system" || nyvox_core::settings::SUPPORTED_LOCALES.contains(&loc);
        assert!(accepts("ko"));
        assert!(accepts("system"));
        assert!(accepts("zh-TW"));
        assert!(!accepts("ko-KR"));
        assert!(!accepts("xx"));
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
    fn connection_messages_return_stable_codes() {
        // The backend emits the StableErrorCode debug name as a stable code; the
        // UI maps these to localized `error.<code>` catalog entries.
        assert_eq!(
            connection_message(StableErrorCode::ProviderAuthFailed),
            "ProviderAuthFailed"
        );
        assert_eq!(
            connection_message(StableErrorCode::NetworkUnreachable),
            "NetworkUnreachable"
        );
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

    fn report(
        batch: bool,
        sse: bool,
        realtime: bool,
        shape: RealtimeShape,
        has_batch_fallback: bool,
    ) -> EndpointCapabilityReport {
        EndpointCapabilityReport {
            resolved: batch || sse || realtime,
            from_catalog: true,
            batch_supported: batch,
            sse_supported: sse,
            realtime_supported: realtime,
            realtime_shape: shape,
            has_batch_fallback,
            opus_upload_supported: false,
            upload_metadata: None,
            warnings: Vec::new(),
            error: None,
        }
    }

    #[test]
    fn connection_result_uses_plain_language_per_capability() {
        // realtime-only
        let r = ConnectionTestResult::from_report(report(
            false,
            false,
            true,
            RealtimeShape::Continuous,
            false,
        ));
        assert!(r.ok);
        assert_eq!(r.classification.as_deref(), Some("realtime-only"));
        // The backend returns stable codes; the UI owns the localized wording.
        assert_eq!(r.message, "connection-success-realtime-only");
        assert!(r.from_catalog);

        // both paths
        let r = ConnectionTestResult::from_report(report(
            true,
            true,
            true,
            RealtimeShape::ServerVad,
            true,
        ));
        assert_eq!(r.classification.as_deref(), Some("realtime"));
        assert_eq!(r.message, "connection-success-both");

        // batch-only
        let r = ConnectionTestResult::from_report(report(
            true,
            false,
            false,
            RealtimeShape::None,
            true,
        ));
        assert_eq!(r.classification.as_deref(), Some("batch-only"));
        assert_eq!(r.message, "connection-success-batch");
    }

    #[test]
    fn unresolved_report_becomes_failure() {
        let mut r = report(false, false, false, RealtimeShape::None, false);
        r.resolved = false;
        r.error = Some(StableErrorCode::ProviderAuthFailed);
        let result = ConnectionTestResult::from_report(r);
        assert!(!result.ok);
        assert_eq!(result.error_code.as_deref(), Some("ProviderAuthFailed"));
        assert!(result.classification.is_none());
    }

    #[test]
    fn model_choices_filter_out_non_catalog_models() {
        let choices = build_model_choices(&[
            "gpt-4o-mini-transcribe".to_owned(),
            "gpt-realtime-whisper".to_owned(),
            // Unrelated OpenAI models the account can access are filtered out.
            "gpt-4o".to_owned(),
            "text-embedding-3-small".to_owned(),
            "some-unknown-model".to_owned(),
        ]);
        assert_eq!(choices.len(), 2);
        assert!(choices.iter().all(|c| c.in_catalog));
        assert!(choices[0].recommended);
        assert!(!choices[0].realtime_only);
        assert!(choices[1].realtime_only);
    }

    #[test]
    fn optimized_streaming_status_reflects_profile_and_preference() {
        let mut settings = VoiceInputSettings::default();
        settings.profile = EndpointProfile {
            resolved: true,
            batch_supported: true,
            sse_supported: true,
            realtime_supported: true,
            realtime_shape: RealtimeShape::ServerVad,
            has_batch_fallback: true,
            opus_upload_supported: true,
            measured_endpoint: settings.endpoint_base_url.clone(),
            measured_model: settings.model.clone(),
        };
        let profile = settings.fresh_profile();
        // Default robust preference → batch+sse.
        assert_eq!(
            optimized_streaming_status(&settings, true, &profile),
            "batch+sse"
        );
        settings.path_preference = PathPreference::Realtime;
        assert_eq!(
            optimized_streaming_status(&settings, true, &profile),
            "verified_realtime"
        );
        // No credential → blocked.
        assert_eq!(
            optimized_streaming_status(&settings, false, &profile),
            "blocked"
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

    fn diagnostic_payload(kind: &str) -> SessionEventPayload {
        SessionEventPayload {
            sequence: 42,
            kind: kind.to_owned(),
            hud_state: "recognizing".to_owned(),
            text: Some("private transcript".to_owned()),
            normalized_level: Some(0.5),
            error_code: Some("RecognitionTimeout".to_owned()),
            message: Some("session-rerecognizing".to_owned()),
            endpoint_host: Some("api.openai.com".to_owned()),
            dropped_audio_level_events: 3,
            active_context: None,
        }
    }

    #[test]
    fn local_diagnostics_records_privacy_safe_session_metadata() {
        let state = LocalDiagnosticsState::default();
        state.record_session_event(&diagnostic_payload("diagnostics"));

        let events = state.snapshot();
        assert_eq!(events.len(), 1);
        let event = &events[0];
        assert_eq!(event.sequence, 42);
        assert_eq!(event.kind, "diagnostics");
        assert_eq!(event.hud_state, "recognizing");
        assert!(event.text_present);
        assert_eq!(event.error_code.as_deref(), Some("RecognitionTimeout"));
        assert_eq!(event.message.as_deref(), Some("session-rerecognizing"));
        assert_eq!(event.endpoint_host.as_deref(), Some("api.openai.com"));
        assert_eq!(event.dropped_audio_level_events, 3);
    }

    #[test]
    fn local_diagnostics_skips_audio_level_and_can_clear() {
        let state = LocalDiagnosticsState::default();
        state.record_session_event(&diagnostic_payload("audio-level"));
        assert!(state.snapshot().is_empty());

        state.record_session_event(&diagnostic_payload("state-transition"));
        assert_eq!(state.snapshot().len(), 1);
        state.clear();
        assert!(state.snapshot().is_empty());
    }

    #[test]
    fn local_diagnostics_is_bounded() {
        let state = LocalDiagnosticsState::default();
        for sequence in 0..(LOCAL_DIAGNOSTICS_EVENT_LIMIT as u64 + 5) {
            let mut payload = diagnostic_payload("state-transition");
            payload.sequence = sequence;
            state.record_session_event(&payload);
        }

        let events = state.snapshot();
        assert_eq!(events.len(), LOCAL_DIAGNOSTICS_EVENT_LIMIT);
        assert_eq!(events[0].sequence, 5);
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
    fn realtime_warm_state_reports_expired_session_as_not_fresh() {
        let state = RealtimeWarmState::default();
        let closes = Arc::new(AtomicU64::new(0));
        state.store(WarmedRealtimeSession {
            signature: "signature".to_owned(),
            expires_at: Instant::now() - Duration::from_millis(1),
            session: Box::new(CloseCountingRealtimeSession {
                closes: Arc::clone(&closes),
            }),
        });

        // The maintainer's cheap poll treats an expired session as not fresh, so it
        // re-opens; taking the expired session closes the dead connection.
        assert!(!state.has_unexpired());
        assert!(state.take_matching("signature").is_none());
        assert_eq!(closes.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn realtime_warm_state_reports_fresh_session_as_unexpired() {
        let state = RealtimeWarmState::default();
        let session =
            nyvox_core::mocks::MockRealtimeTranscriptionSession::new("ok".to_owned(), Vec::new());
        state.store(WarmedRealtimeSession {
            signature: "signature".to_owned(),
            expires_at: Instant::now() + Duration::from_secs(1),
            session: Box::new(session),
        });

        assert!(state.has_unexpired());
    }

    #[test]
    fn realtime_warming_respects_privacy_acknowledgement() {
        // A fresh, realtime-capable profile so realtime is the active path; this
        // isolates the disclosure acknowledgement and the active-path requirement.
        let mut settings = VoiceInputSettings::default();
        settings.profile = EndpointProfile {
            resolved: true,
            batch_supported: false,
            sse_supported: false,
            realtime_supported: true,
            realtime_shape: RealtimeShape::ServerVad,
            has_batch_fallback: false,
            opus_upload_supported: false,
            measured_endpoint: settings.endpoint_base_url.clone(),
            measured_model: settings.model.clone(),
        };

        // Disclosure off → never warm, even on an active realtime path.
        settings.remote_disclosure_acknowledged = false;
        assert!(!realtime_warming_enabled(&settings));

        // Disclosure on + realtime is the active path → warm.
        settings.remote_disclosure_acknowledged = true;
        assert!(realtime_warming_enabled(&settings));

        // Disclosure on but realtime is no longer the active path → not warm.
        settings.profile.realtime_supported = false;
        assert!(!realtime_warming_enabled(&settings));
    }
}
