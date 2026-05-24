use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::insertion::OutputMode;
use crate::post_processing::{OutputScript, PunctuationWidth};
use crate::types::{LanguagePreference, StableErrorCode};

const DEFAULT_ENDPOINT_BASE_URL: &str = "https://api.openai.com/v1";
const DEFAULT_MODEL: &str = "gpt-4o-mini-transcribe";
const DEFAULT_HOTKEY: &str = "CmdOrCtrl+Shift+Space";
/// Sentinel UI locale meaning "follow the OS locale". Resolved by the UI.
const DEFAULT_LOCALE: &str = "system";
/// Default appearance theme: "system" follows the OS color scheme (resolved in
/// the UI); otherwise an explicit "light" / "dark".
const DEFAULT_THEME: &str = "system";
const ENV_API_KEY: &str = "NYVOX_API_KEY";
/// Seeded recognition prompt. `language=zh` returns Simplified across the OpenAI
/// transcription models, so the default prompt steers Traditional output. Empty
/// (after the user clears it) sends no prompt.
pub const DEFAULT_TRADITIONAL_CHINESE_PROMPT: &str = "請以繁體中文輸出。";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceInputSettings {
    pub activation_mode: ActivationMode,
    pub hotkey: String,
    pub hotkey_binding: HotkeyBinding,
    pub language: LanguagePreference,
    /// UI display locale (distinct from `language`, which is the recognition
    /// language). The sentinel "system" follows the OS locale; otherwise a
    /// supported BCP-47-ish tag such as "en", "zh-TW", "zh-CN", "ja", "es".
    pub locale: String,
    /// Appearance theme preference: "system" (follow OS), "light", or "dark".
    /// A non-secret UI preference; the effective light/dark theme is resolved per
    /// window in the UI.
    pub theme: String,
    pub endpoint_base_url: String,
    /// Primary recognition model (realtime when the profile proves it; otherwise
    /// the batch/SSE model). Chosen from the catalog/discovery dropdown.
    pub model: String,
    /// Whether the endpoint is the default OpenAI endpoint or a user-set custom
    /// one. v1 has no provider catalog; this is a lightweight escape hatch.
    pub custom_endpoint: bool,
    /// Explicit recognition channel: batch, SSE, or realtime.
    pub path_preference: PathPreference,
    pub partial_transcripts: bool,
    pub output_mode: OutputMode,
    pub onboarding_complete: bool,
    pub onboarding_dismissed: bool,
    pub remote_disclosure_acknowledged: bool,
    /// User preference mirrored from the platform launch-at-login backend after
    /// successful enable/disable operations. The backend remains the source of
    /// truth when diagnostics are read.
    pub launch_at_login: bool,
    /// Whether new voice activation should be paused while the app remains
    /// running in the background.
    pub listening_paused: bool,
    pub capture_limits: CaptureLimitSettings,
    /// Experimental speech/no-speech backend. Energy is the stable default; WebRTC
    /// modes are exposed only in developer capture settings.
    pub vad_backend: VadBackend,
    /// Free-text recognition prompt sent to the provider. Language guidance is
    /// expressed here (seeded with a Traditional-Chinese hint); empty sends no
    /// prompt.
    pub prompt: String,
    /// Reveals advanced diagnostics / implementation-detail UI when true.
    pub developer_mode: bool,
    /// Faithful output script normalization (Off / Traditional / Simplified).
    /// Output-only; distinct from the recognition `language`.
    pub output_script: OutputScript,
    /// Insert spaces between CJK and adjacent half-width content.
    pub auto_spacing: bool,
    /// Punctuation width normalization (Off / FullWidth).
    pub punctuation_width: PunctuationWidth,
    /// Whether the active foreground window title may be sent to the remote
    /// recognition provider as a `Current title: <title>` context fragment.
    /// Privacy-bounded and **opt-in** (default false): titles can contain
    /// sensitive strings, so they are never sent unless the user enables this.
    /// Local developer diagnostics may still show the title regardless.
    pub share_active_window_title: bool,
    /// Resolved endpoint profile (supported paths + realtime session shape +
    /// batch-fallback availability) and the endpoint/model it was measured
    /// against. Used to pick the recognition path without re-resolving every
    /// session.
    pub profile: EndpointProfile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum VadBackend {
    #[default]
    Energy,
    WebRtcRelaxed,
    WebRtcNormal,
    WebRtcAggressive,
}

impl VadBackend {
    pub fn as_str(&self) -> &'static str {
        match self {
            VadBackend::Energy => "energy",
            VadBackend::WebRtcRelaxed => "webrtc-relaxed",
            VadBackend::WebRtcNormal => "webrtc-normal",
            VadBackend::WebRtcAggressive => "webrtc-aggressive",
        }
    }

    pub fn from_str_lenient(value: &str) -> Self {
        match value {
            "webrtc-relaxed" => VadBackend::WebRtcRelaxed,
            "webrtc-normal" => VadBackend::WebRtcNormal,
            "webrtc-aggressive" => VadBackend::WebRtcAggressive,
            _ => VadBackend::Energy,
        }
    }
}

impl VoiceInputSettings {
    /// The profile to act on for the *current* endpoint/model: the persisted
    /// value if it was measured against them, otherwise a stale/unknown profile.
    pub fn fresh_profile(&self) -> EndpointProfile {
        if self.profile_is_fresh() {
            self.profile.clone()
        } else {
            EndpointProfile::unknown()
        }
    }

    /// True when the persisted profile was measured against the current
    /// endpoint and model (and is therefore safe to drive a session with).
    pub fn profile_is_fresh(&self) -> bool {
        self.profile.is_known()
            && self.profile.measured_endpoint == self.endpoint_base_url
            && self.profile.measured_model == self.model
    }
}

/// The realtime session shape that actually streams transcript deltas for a
/// model. `continuous` = manual commit / `turn_detection=null` (token-by-token);
/// `server-vad` = `turn_detection=server_vad` (segments at pauses).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RealtimeShape {
    #[default]
    None,
    Continuous,
    ServerVad,
}

impl RealtimeShape {
    pub fn as_str(&self) -> &'static str {
        match self {
            RealtimeShape::None => "none",
            RealtimeShape::Continuous => "continuous",
            RealtimeShape::ServerVad => "server-vad",
        }
    }

    pub fn from_str_lenient(value: &str) -> Self {
        match value {
            "continuous" => RealtimeShape::Continuous,
            "server-vad" => RealtimeShape::ServerVad,
            _ => RealtimeShape::None,
        }
    }
}

/// Explicit recognition channel. Older settings that stored `robust` map to
/// `batch` so the app no longer silently chooses between batch/SSE/realtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PathPreference {
    #[default]
    Batch,
    Sse,
    Realtime,
}

impl PathPreference {
    pub fn as_str(&self) -> &'static str {
        match self {
            PathPreference::Batch => "batch",
            PathPreference::Sse => "sse",
            PathPreference::Realtime => "realtime",
        }
    }

    pub fn from_str_lenient(value: &str) -> Self {
        match value {
            "sse" => PathPreference::Sse,
            "realtime" => PathPreference::Realtime,
            "robust" | "batch" => PathPreference::Batch,
            _ => PathPreference::Batch,
        }
    }
}

/// Persisted resolved endpoint profile: the supported recognition paths, the
/// working realtime session shape, whether a batch fallback path exists, and the
/// endpoint/model it was measured against (the staleness key). Replaces the old
/// 4-value `DetectedCapability` enum, which could not express realtime-only
/// (no-batch) models nor the session shape needed to open them.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct EndpointProfile {
    /// False until a resolution (catalog lookup or behavioral probe) has set it.
    pub resolved: bool,
    pub batch_supported: bool,
    pub sse_supported: bool,
    pub realtime_supported: bool,
    pub realtime_shape: RealtimeShape,
    pub has_batch_fallback: bool,
    /// Whether the endpoint/model is known to accept Ogg/Opus uploads on the
    /// batch/SSE path. Set explicitly (not inferred from batch/SSE support);
    /// `true` only for the OpenAI default endpoint, so unknown/custom endpoints
    /// stay on the verified WAV encoder.
    pub opus_upload_supported: bool,
    pub measured_endpoint: String,
    pub measured_model: String,
}

impl EndpointProfile {
    /// An unresolved/unknown profile. The runtime treats this as "re-resolve
    /// before driving a session".
    pub fn unknown() -> Self {
        Self::default()
    }

    pub fn is_known(&self) -> bool {
        self.resolved
    }

    /// How many concrete recognition channels the profile proves.
    pub fn proven_path_count(&self) -> usize {
        usize::from(self.batch_supported)
            + usize::from(self.sse_supported)
            + usize::from(self.realtime_supported)
    }

    /// True when more than one concrete channel is proven.
    pub fn offers_path_choice(&self) -> bool {
        self.proven_path_count() > 1
    }

    /// True when the explicitly selected channel is proven for this profile.
    pub fn supports_path(&self, preference: PathPreference) -> bool {
        match preference {
            PathPreference::Batch => self.batch_supported,
            PathPreference::Sse => self.sse_supported,
            PathPreference::Realtime => self.realtime_supported,
        }
    }

    pub fn prefers_realtime(&self, preference: PathPreference) -> bool {
        self.realtime_supported && matches!(preference, PathPreference::Realtime)
    }

    /// Plain capability label for diagnostics / dev display. Not user-facing copy.
    pub fn capability_label(&self) -> &'static str {
        if !self.resolved {
            "unknown"
        } else if self.realtime_supported && !self.batch_supported {
            "realtime-only"
        } else if self.realtime_supported {
            "realtime"
        } else if self.sse_supported {
            "batch+sse"
        } else if self.batch_supported {
            "batch-only"
        } else {
            "unknown"
        }
    }
}

impl VoiceInputSettings {
    pub fn validate(self) -> SettingsValidationResult {
        let defaults = Self::default();
        let mut settings = self;
        let mut issues = Vec::new();

        if settings.hotkey.trim().is_empty() {
            issues.push(SettingsValidationIssue::InvalidHotkey);
            settings.hotkey = defaults.hotkey;
        }
        match HotkeyBinding::parse(&settings.hotkey_binding.normalized) {
            Ok(binding) => {
                settings.hotkey_binding = binding;
                settings.hotkey = settings.hotkey_binding.normalized.clone();
            }
            Err(_) => match HotkeyBinding::parse(&settings.hotkey) {
                Ok(binding) => {
                    settings.hotkey_binding = binding;
                    settings.hotkey = settings.hotkey_binding.normalized.clone();
                }
                Err(_) => {
                    issues.push(SettingsValidationIssue::InvalidHotkey);
                    settings.hotkey_binding = defaults.hotkey_binding;
                    settings.hotkey = settings.hotkey_binding.normalized.clone();
                }
            },
        }

        if settings.endpoint_base_url.trim().is_empty() {
            issues.push(SettingsValidationIssue::InvalidEndpointBaseUrl);
            settings.endpoint_base_url = defaults.endpoint_base_url;
        }

        if settings.model.trim().is_empty() {
            issues.push(SettingsValidationIssue::InvalidModel);
            settings.model = defaults.model;
        }

        if settings.capture_limits.min_recording > settings.capture_limits.max_recording
            || settings.capture_limits.max_recording.is_zero()
        {
            issues.push(SettingsValidationIssue::InvalidCaptureLimits);
            settings.capture_limits = defaults.capture_limits;
        }

        if matches!(settings.output_mode, OutputMode::PreviewFirst) {
            issues.push(SettingsValidationIssue::UnsupportedOutputMode);
            settings.output_mode = defaults.output_mode;
        }

        SettingsValidationResult { settings, issues }
    }
}

impl Default for VoiceInputSettings {
    fn default() -> Self {
        Self {
            activation_mode: ActivationMode::PushToTalk,
            hotkey: DEFAULT_HOTKEY.to_owned(),
            hotkey_binding: HotkeyBinding::default(),
            language: LanguagePreference::MixedTraditionalChineseEnglish,
            locale: DEFAULT_LOCALE.to_owned(),
            theme: DEFAULT_THEME.to_owned(),
            endpoint_base_url: DEFAULT_ENDPOINT_BASE_URL.to_owned(),
            model: DEFAULT_MODEL.to_owned(),
            custom_endpoint: false,
            path_preference: PathPreference::Batch,
            partial_transcripts: true,
            output_mode: OutputMode::AutoInsert,
            onboarding_complete: false,
            onboarding_dismissed: false,
            remote_disclosure_acknowledged: false,
            launch_at_login: false,
            listening_paused: false,
            capture_limits: CaptureLimitSettings::default(),
            vad_backend: VadBackend::Energy,
            prompt: DEFAULT_TRADITIONAL_CHINESE_PROMPT.to_owned(),
            developer_mode: false,
            output_script: OutputScript::Traditional,
            auto_spacing: true,
            punctuation_width: PunctuationWidth::Off,
            // Opt-in: titles can be sensitive, so default to not sending them.
            share_active_window_title: false,
            profile: EndpointProfile::unknown(),
        }
    }
}

fn output_script_to_str(value: OutputScript) -> &'static str {
    match value {
        OutputScript::Off => "off",
        OutputScript::Traditional => "traditional",
        OutputScript::Simplified => "simplified",
    }
}

fn parse_output_script(value: &str) -> Option<OutputScript> {
    match value.trim().to_ascii_lowercase().as_str() {
        "off" | "none" => Some(OutputScript::Off),
        "traditional" | "trad" | "zh-tw" | "zh-hant" => Some(OutputScript::Traditional),
        "simplified" | "simp" | "zh-cn" | "zh-hans" => Some(OutputScript::Simplified),
        _ => None,
    }
}

fn punctuation_width_to_str(value: PunctuationWidth) -> &'static str {
    match value {
        PunctuationWidth::Off => "off",
        PunctuationWidth::FullWidth => "full-width",
    }
}

fn parse_punctuation_width(value: &str) -> Option<PunctuationWidth> {
    match value.trim().to_ascii_lowercase().as_str() {
        "off" | "none" | "leave" | "leave-unchanged" => Some(PunctuationWidth::Off),
        "full-width" | "fullwidth" | "full" => Some(PunctuationWidth::FullWidth),
        _ => None,
    }
}

/// Locale-derived formatting defaults for settings files that predate these
/// fields. Chinese-first: zh-CN/Hans → Simplified, other zh and the `system`
/// sentinel → Traditional, everything else (en/ja/ko/es) → off.
fn formatting_defaults_for_locale(locale: &str) -> (OutputScript, bool) {
    let lower = locale.trim().to_ascii_lowercase();
    if lower.starts_with("zh") {
        if lower.contains("cn") || lower.contains("hans") || lower.contains("sg") {
            (OutputScript::Simplified, true)
        } else {
            (OutputScript::Traditional, true)
        }
    } else if lower == DEFAULT_LOCALE {
        (OutputScript::Traditional, true)
    } else {
        (OutputScript::Off, false)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureLimitSettings {
    pub min_recording: Duration,
    pub max_recording: Duration,
    pub pre_roll: Duration,
    pub post_roll: Duration,
}

impl Default for CaptureLimitSettings {
    fn default() -> Self {
        Self {
            min_recording: Duration::from_millis(300),
            max_recording: Duration::from_secs(60),
            pre_roll: Duration::from_millis(200),
            post_roll: Duration::from_millis(300),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActivationMode {
    PushToTalk,
    Toggle,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyBinding {
    pub normalized: String,
    pub display_label: String,
    pub backend_preference: HotkeyBackendPreference,
    pub keys: Vec<HotkeyKey>,
    pub custom_combination: bool,
}

impl HotkeyBinding {
    pub fn parse(input: &str) -> Result<Self, HotkeyBindingError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(HotkeyBindingError::Empty);
        }

        let custom_combination = trimmed.contains('&');
        let raw_parts = if custom_combination {
            trimmed.split('&').collect::<Vec<_>>()
        } else {
            trimmed.split('+').collect::<Vec<_>>()
        };
        if raw_parts.len() < 2 && custom_combination {
            return Err(HotkeyBindingError::Invalid);
        }

        let mut keys = Vec::new();
        for raw in raw_parts {
            let key = HotkeyKey::parse(raw.trim())?;
            if keys.iter().any(|existing: &HotkeyKey| existing == &key) {
                return Err(HotkeyBindingError::DuplicateKey);
            }
            keys.push(key);
        }
        if keys.is_empty() {
            return Err(HotkeyBindingError::Empty);
        }

        let separator = if custom_combination { " & " } else { "+" };
        let normalized = keys
            .iter()
            .map(|key| key.token.as_str())
            .collect::<Vec<_>>()
            .join(separator);
        let backend_preference = if custom_combination
            || keys.iter().any(|key| key.requires_low_level_backend())
            || (keys.len() == 1 && keys[0].is_modifier())
        {
            HotkeyBackendPreference::LowLevel
        } else {
            HotkeyBackendPreference::Auto
        };

        Ok(Self {
            display_label: normalized.clone(),
            normalized,
            backend_preference,
            keys,
            custom_combination,
        })
    }

    pub fn default_binding() -> Self {
        Self::parse(DEFAULT_HOTKEY).expect("default hotkey parses")
    }

    pub fn backend_label(&self) -> &'static str {
        match self.backend_preference {
            HotkeyBackendPreference::Auto => "auto",
            HotkeyBackendPreference::StandardShortcut => "standard-shortcut",
            HotkeyBackendPreference::LowLevel => "low-level",
        }
    }
}

impl Default for HotkeyBinding {
    fn default() -> Self {
        Self::default_binding()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HotkeyBackendPreference {
    Auto,
    StandardShortcut,
    LowLevel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyKey {
    pub token: String,
    pub kind: HotkeyKeyKind,
}

impl HotkeyKey {
    fn parse(input: &str) -> Result<Self, HotkeyBindingError> {
        let token = normalize_hotkey_token(input)?;
        let kind = if let Some(hex) = token.strip_prefix("vk") {
            HotkeyKeyKind::VirtualKey(parse_hex_u16(hex)?)
        } else if let Some(hex) = token.strip_prefix("sc") {
            HotkeyKeyKind::ScanCode(parse_hex_u16(hex)?)
        } else {
            HotkeyKeyKind::Named(token.clone())
        };
        Ok(Self { token, kind })
    }

    pub fn requires_low_level_backend(&self) -> bool {
        match &self.kind {
            HotkeyKeyKind::VirtualKey(_) | HotkeyKeyKind::ScanCode(_) => true,
            HotkeyKeyKind::Named(token) => {
                is_side_specific_modifier(token)
                    || is_media_key(token)
                    || token == "AppsKey"
                    || token == "CapsLock"
                    || function_key_number(token).is_some_and(|n| n > 12)
            }
        }
    }

    fn is_modifier(&self) -> bool {
        matches!(&self.kind, HotkeyKeyKind::Named(token) if is_modifier_token(token))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HotkeyKeyKind {
    Named(String),
    VirtualKey(u16),
    ScanCode(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HotkeyBindingError {
    Empty,
    Invalid,
    InvalidHexToken,
    DuplicateKey,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsValidationResult {
    pub settings: VoiceInputSettings,
    pub issues: Vec<SettingsValidationIssue>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingsValidationIssue {
    InvalidHotkey,
    InvalidEndpointBaseUrl,
    InvalidModel,
    InvalidCaptureLimits,
    UnsupportedOutputMode,
}

#[derive(Clone, Debug)]
pub struct PersistentSettingsStore {
    path: PathBuf,
}

impl PersistentSettingsStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn load(&self) -> Result<SettingsValidationResult, StableErrorCode> {
        if !self.path.exists() {
            return Ok(VoiceInputSettings::default().validate());
        }

        let raw = fs::read_to_string(&self.path).map_err(|_| StableErrorCode::Internal)?;
        let file = SettingsFile::from_json(&raw).ok_or(StableErrorCode::Internal)?;
        Ok(file.into_settings().validate())
    }

    pub fn save(&self, settings: &VoiceInputSettings) -> Result<(), StableErrorCode> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|_| StableErrorCode::Internal)?;
        }
        fs::write(&self.path, SettingsFile::from(settings).to_json())
            .map_err(|_| StableErrorCode::Internal)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SettingsFile {
    activation_mode: String,
    hotkey: String,
    hotkey_binding: String,
    language: String,
    locale: String,
    theme: String,
    endpoint_base_url: String,
    model: String,
    custom_endpoint: bool,
    path_preference: String,
    partial_transcripts: bool,
    output_mode: String,
    onboarding_complete: bool,
    onboarding_dismissed: bool,
    remote_disclosure_acknowledged: bool,
    launch_at_login: bool,
    listening_paused: bool,
    min_recording_ms: u64,
    max_recording_ms: u64,
    pre_roll_ms: u64,
    post_roll_ms: u64,
    vad_backend: String,
    prompt: String,
    developer_mode: bool,
    output_script: String,
    auto_spacing: bool,
    punctuation_width: String,
    share_active_window_title: bool,
    profile_resolved: bool,
    profile_batch_supported: bool,
    profile_sse_supported: bool,
    profile_realtime_supported: bool,
    profile_realtime_shape: String,
    profile_has_batch_fallback: bool,
    profile_opus_upload_supported: bool,
    profile_measured_endpoint: String,
    profile_measured_model: String,
}

impl SettingsFile {
    fn into_settings(self) -> VoiceInputSettings {
        VoiceInputSettings {
            activation_mode: parse_activation_mode(&self.activation_mode),
            hotkey: self.hotkey.clone(),
            hotkey_binding: HotkeyBinding::parse(&self.hotkey_binding)
                .or_else(|_| HotkeyBinding::parse(&self.hotkey))
                .unwrap_or_default(),
            language: parse_language(&self.language),
            locale: normalize_locale(&self.locale),
            theme: normalize_theme(&self.theme),
            endpoint_base_url: self.endpoint_base_url,
            model: self.model,
            custom_endpoint: self.custom_endpoint,
            path_preference: PathPreference::from_str_lenient(&self.path_preference),
            partial_transcripts: self.partial_transcripts,
            output_mode: parse_output_mode(&self.output_mode),
            onboarding_complete: self.onboarding_complete,
            onboarding_dismissed: self.onboarding_dismissed,
            remote_disclosure_acknowledged: self.remote_disclosure_acknowledged,
            launch_at_login: self.launch_at_login,
            listening_paused: self.listening_paused,
            capture_limits: CaptureLimitSettings {
                min_recording: Duration::from_millis(self.min_recording_ms),
                max_recording: Duration::from_millis(self.max_recording_ms),
                pre_roll: Duration::from_millis(self.pre_roll_ms),
                post_roll: Duration::from_millis(self.post_roll_ms),
            },
            vad_backend: VadBackend::from_str_lenient(&self.vad_backend),
            prompt: self.prompt,
            developer_mode: self.developer_mode,
            output_script: parse_output_script(&self.output_script).unwrap_or(OutputScript::Off),
            auto_spacing: self.auto_spacing,
            punctuation_width: parse_punctuation_width(&self.punctuation_width)
                .unwrap_or(PunctuationWidth::Off),
            share_active_window_title: self.share_active_window_title,
            profile: EndpointProfile {
                resolved: self.profile_resolved,
                batch_supported: self.profile_batch_supported,
                sse_supported: self.profile_sse_supported,
                realtime_supported: self.profile_realtime_supported,
                realtime_shape: RealtimeShape::from_str_lenient(&self.profile_realtime_shape),
                has_batch_fallback: self.profile_has_batch_fallback,
                opus_upload_supported: self.profile_opus_upload_supported,
                measured_endpoint: self.profile_measured_endpoint,
                measured_model: self.profile_measured_model,
            },
        }
    }

    fn to_json(&self) -> String {
        format!(
            concat!(
                "{{\n",
                "  \"activation_mode\": \"{}\",\n",
                "  \"hotkey\": \"{}\",\n",
                "  \"hotkey_binding\": \"{}\",\n",
                "  \"language\": \"{}\",\n",
                "  \"locale\": \"{}\",\n",
                "  \"theme\": \"{}\",\n",
                "  \"endpoint_base_url\": \"{}\",\n",
                "  \"model\": \"{}\",\n",
                "  \"custom_endpoint\": {},\n",
                "  \"path_preference\": \"{}\",\n",
                "  \"partial_transcripts\": {},\n",
                "  \"output_mode\": \"{}\",\n",
                "  \"output_script\": \"{}\",\n",
                "  \"auto_spacing\": {},\n",
                "  \"punctuation_width\": \"{}\",\n",
                "  \"share_active_window_title\": {},\n",
                "  \"onboarding_complete\": {},\n",
                "  \"onboarding_dismissed\": {},\n",
                "  \"remote_disclosure_acknowledged\": {},\n",
                "  \"launch_at_login\": {},\n",
                "  \"listening_paused\": {},\n",
                "  \"min_recording_ms\": {},\n",
                "  \"max_recording_ms\": {},\n",
                "  \"pre_roll_ms\": {},\n",
                "  \"post_roll_ms\": {},\n",
                "  \"vad_backend\": \"{}\",\n",
                "  \"prompt\": \"{}\",\n",
                "  \"developer_mode\": {},\n",
                "  \"profile_resolved\": {},\n",
                "  \"profile_batch_supported\": {},\n",
                "  \"profile_sse_supported\": {},\n",
                "  \"profile_realtime_supported\": {},\n",
                "  \"profile_realtime_shape\": \"{}\",\n",
                "  \"profile_has_batch_fallback\": {},\n",
                "  \"profile_opus_upload_supported\": {},\n",
                "  \"profile_measured_endpoint\": \"{}\",\n",
                "  \"profile_measured_model\": \"{}\"\n",
                "}}\n"
            ),
            escape_json(&self.activation_mode),
            escape_json(&self.hotkey),
            escape_json(&self.hotkey_binding),
            escape_json(&self.language),
            escape_json(&self.locale),
            escape_json(&self.theme),
            escape_json(&self.endpoint_base_url),
            escape_json(&self.model),
            self.custom_endpoint,
            escape_json(&self.path_preference),
            self.partial_transcripts,
            escape_json(&self.output_mode),
            escape_json(&self.output_script),
            self.auto_spacing,
            escape_json(&self.punctuation_width),
            self.share_active_window_title,
            self.onboarding_complete,
            self.onboarding_dismissed,
            self.remote_disclosure_acknowledged,
            self.launch_at_login,
            self.listening_paused,
            self.min_recording_ms,
            self.max_recording_ms,
            self.pre_roll_ms,
            self.post_roll_ms,
            escape_json(&self.vad_backend),
            escape_json(&self.prompt),
            self.developer_mode,
            self.profile_resolved,
            self.profile_batch_supported,
            self.profile_sse_supported,
            self.profile_realtime_supported,
            escape_json(&self.profile_realtime_shape),
            self.profile_has_batch_fallback,
            self.profile_opus_upload_supported,
            escape_json(&self.profile_measured_endpoint),
            escape_json(&self.profile_measured_model),
        )
    }

    fn from_json(input: &str) -> Option<Self> {
        let locale = json_string(input, "locale").unwrap_or_else(|| DEFAULT_LOCALE.to_owned());
        let (default_script, default_spacing) = formatting_defaults_for_locale(&locale);
        Some(Self {
            activation_mode: json_string(input, "activation_mode")?,
            hotkey: json_string(input, "hotkey")?,
            hotkey_binding: json_string(input, "hotkey_binding")
                .or_else(|| json_string(input, "hotkey"))?,
            language: json_string(input, "language")?,
            locale: locale.clone(),
            // Older files predate the theme preference → default "system".
            theme: json_string(input, "theme").unwrap_or_else(|| DEFAULT_THEME.to_owned()),
            endpoint_base_url: json_string(input, "endpoint_base_url")?,
            model: json_string(input, "model")?,
            partial_transcripts: json_bool(input, "partial_transcripts")?,
            output_mode: json_string(input, "output_mode")?,
            output_script: json_string(input, "output_script")
                .unwrap_or_else(|| output_script_to_str(default_script).to_owned()),
            auto_spacing: json_bool(input, "auto_spacing").unwrap_or(default_spacing),
            punctuation_width: json_string(input, "punctuation_width")
                .unwrap_or_else(|| "off".to_owned()),
            // Older files predate this opt-in privacy setting → default off.
            share_active_window_title: json_bool(input, "share_active_window_title")
                .unwrap_or(false),
            onboarding_complete: json_bool(input, "onboarding_complete")?,
            onboarding_dismissed: json_bool(input, "onboarding_dismissed").unwrap_or(false),
            remote_disclosure_acknowledged: json_bool(input, "remote_disclosure_acknowledged")?,
            launch_at_login: json_bool(input, "launch_at_login").unwrap_or(false),
            listening_paused: json_bool(input, "listening_paused").unwrap_or(false),
            min_recording_ms: json_u64(input, "min_recording_ms")?,
            max_recording_ms: json_u64(input, "max_recording_ms")?,
            pre_roll_ms: json_u64(input, "pre_roll_ms")?,
            post_roll_ms: json_u64(input, "post_roll_ms")?,
            vad_backend: json_string(input, "vad_backend").unwrap_or_else(|| "energy".to_owned()),
            // New fields default for backward compatibility with older settings.json.
            // An older file without a saved prompt is seeded with the TC hint.
            custom_endpoint: json_bool(input, "custom_endpoint").unwrap_or(false),
            path_preference: json_string(input, "path_preference")
                .unwrap_or_else(|| "batch".to_owned()),
            prompt: json_string(input, "prompt")
                .unwrap_or_else(|| DEFAULT_TRADITIONAL_CHINESE_PROMPT.to_owned()),
            developer_mode: json_bool(input, "developer_mode").unwrap_or(false),
            // Older files have no profile fields → stale/unknown, re-resolved on
            // next connect.
            profile_resolved: json_bool(input, "profile_resolved").unwrap_or(false),
            profile_batch_supported: json_bool(input, "profile_batch_supported").unwrap_or(false),
            profile_sse_supported: json_bool(input, "profile_sse_supported").unwrap_or(false),
            profile_realtime_supported: json_bool(input, "profile_realtime_supported")
                .unwrap_or(false),
            profile_realtime_shape: json_string(input, "profile_realtime_shape")
                .unwrap_or_else(|| "none".to_owned()),
            profile_has_batch_fallback: json_bool(input, "profile_has_batch_fallback")
                .unwrap_or(false),
            profile_opus_upload_supported: json_bool(input, "profile_opus_upload_supported")
                .unwrap_or(false),
            profile_measured_endpoint: json_string(input, "profile_measured_endpoint")
                .unwrap_or_default(),
            profile_measured_model: json_string(input, "profile_measured_model")
                .unwrap_or_default(),
        })
    }
}

impl From<&VoiceInputSettings> for SettingsFile {
    fn from(settings: &VoiceInputSettings) -> Self {
        Self {
            activation_mode: match settings.activation_mode {
                ActivationMode::PushToTalk => "push-to-talk",
                ActivationMode::Toggle => "toggle",
            }
            .to_owned(),
            hotkey: settings.hotkey.clone(),
            hotkey_binding: settings.hotkey_binding.normalized.clone(),
            language: match settings.language {
                LanguagePreference::TraditionalChinese => "zh-TW",
                LanguagePreference::English => "en",
                LanguagePreference::MixedTraditionalChineseEnglish => "mixed-zh-en",
                LanguagePreference::Auto => "auto",
            }
            .to_owned(),
            locale: settings.locale.clone(),
            theme: settings.theme.clone(),
            endpoint_base_url: settings.endpoint_base_url.clone(),
            model: settings.model.clone(),
            custom_endpoint: settings.custom_endpoint,
            path_preference: settings.path_preference.as_str().to_owned(),
            partial_transcripts: settings.partial_transcripts,
            output_mode: match settings.output_mode {
                OutputMode::AutoInsert => "auto-insert",
                OutputMode::ClipboardOnly => "clipboard-only",
                OutputMode::PreviewFirst => "preview-first",
            }
            .to_owned(),
            onboarding_complete: settings.onboarding_complete,
            onboarding_dismissed: settings.onboarding_dismissed,
            remote_disclosure_acknowledged: settings.remote_disclosure_acknowledged,
            launch_at_login: settings.launch_at_login,
            listening_paused: settings.listening_paused,
            min_recording_ms: settings.capture_limits.min_recording.as_millis() as u64,
            max_recording_ms: settings.capture_limits.max_recording.as_millis() as u64,
            pre_roll_ms: settings.capture_limits.pre_roll.as_millis() as u64,
            post_roll_ms: settings.capture_limits.post_roll.as_millis() as u64,
            vad_backend: settings.vad_backend.as_str().to_owned(),
            prompt: settings.prompt.clone(),
            developer_mode: settings.developer_mode,
            output_script: output_script_to_str(settings.output_script).to_owned(),
            auto_spacing: settings.auto_spacing,
            punctuation_width: punctuation_width_to_str(settings.punctuation_width).to_owned(),
            share_active_window_title: settings.share_active_window_title,
            profile_resolved: settings.profile.resolved,
            profile_batch_supported: settings.profile.batch_supported,
            profile_sse_supported: settings.profile.sse_supported,
            profile_realtime_supported: settings.profile.realtime_supported,
            profile_realtime_shape: settings.profile.realtime_shape.as_str().to_owned(),
            profile_has_batch_fallback: settings.profile.has_batch_fallback,
            profile_opus_upload_supported: settings.profile.opus_upload_supported,
            profile_measured_endpoint: settings.profile.measured_endpoint.clone(),
            profile_measured_model: settings.profile.measured_model.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApiKeyCredential {
    pub value: String,
    pub source: CredentialSource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CredentialSource {
    Keychain,
    Environment,
}

pub trait ApiKeyStore {
    fn save_api_key(&self, api_key: &str) -> Result<(), StableErrorCode>;
    fn load_api_key(&self) -> Result<Option<String>, StableErrorCode>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct KeychainUnavailableStore;

impl ApiKeyStore for KeychainUnavailableStore {
    fn save_api_key(&self, _api_key: &str) -> Result<(), StableErrorCode> {
        Err(StableErrorCode::CredentialStorageUnavailable)
    }

    fn load_api_key(&self) -> Result<Option<String>, StableErrorCode> {
        Ok(None)
    }
}

pub fn load_api_key_with_env_override(
    store: &dyn ApiKeyStore,
) -> Result<Option<ApiKeyCredential>, StableErrorCode> {
    if let Ok(value) = std::env::var(ENV_API_KEY) {
        if !value.trim().is_empty() {
            return Ok(Some(ApiKeyCredential {
                value,
                source: CredentialSource::Environment,
            }));
        }
    }

    Ok(store.load_api_key()?.map(|value| ApiKeyCredential {
        value,
        source: CredentialSource::Keychain,
    }))
}

fn parse_activation_mode(value: &str) -> ActivationMode {
    match value {
        "toggle" => ActivationMode::Toggle,
        _ => ActivationMode::PushToTalk,
    }
}

fn parse_language(value: &str) -> LanguagePreference {
    match value {
        "zh-TW" => LanguagePreference::TraditionalChinese,
        "en" => LanguagePreference::English,
        "auto" => LanguagePreference::Auto,
        _ => LanguagePreference::MixedTraditionalChineseEnglish,
    }
}

/// UI locales the catalog ships. `en` is the fallback/source of truth. CJK-first
/// product positioning: Chinese, Japanese, and Korean are first-class locales.
pub const SUPPORTED_LOCALES: [&str; 6] = ["en", "zh-TW", "zh-CN", "ja", "ko", "es"];

/// Keep a stored locale to the sentinel "system" or a supported tag; anything
/// else (corrupt/old value) resolves back to "system" so the UI follows the OS.
fn normalize_locale(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed == DEFAULT_LOCALE || SUPPORTED_LOCALES.contains(&trimmed) {
        trimmed.to_owned()
    } else {
        DEFAULT_LOCALE.to_owned()
    }
}

/// Appearance themes the UI understands. "system" follows the OS color scheme.
pub const SUPPORTED_THEMES: [&str; 3] = ["system", "light", "dark"];

/// Keep a stored theme to "system" / "light" / "dark"; anything else (corrupt or
/// old value) resolves back to "system" so the UI follows the OS.
fn normalize_theme(value: &str) -> String {
    let trimmed = value.trim();
    if SUPPORTED_THEMES.contains(&trimmed) {
        trimmed.to_owned()
    } else {
        DEFAULT_THEME.to_owned()
    }
}

fn parse_output_mode(value: &str) -> OutputMode {
    match value {
        "clipboard-only" => OutputMode::ClipboardOnly,
        "preview-first" => OutputMode::PreviewFirst,
        _ => OutputMode::AutoInsert,
    }
}

fn normalize_hotkey_token(input: &str) -> Result<String, HotkeyBindingError> {
    let token = input.trim();
    if token.is_empty() || token.contains(char::is_whitespace) {
        return Err(HotkeyBindingError::Invalid);
    }
    let lower = token.to_ascii_lowercase();
    if lower.starts_with("vk") && lower.len() > 2 {
        let value = parse_hex_u16(&lower[2..])?;
        return Ok(format!("vk{value:02X}"));
    }
    if lower.starts_with("sc") && lower.len() > 2 {
        let value = parse_hex_u16(&lower[2..])?;
        return Ok(format!("sc{value:03X}"));
    }

    let normalized = match lower.as_str() {
        "cmdorctrl" | "commandorcontrol" | "mod" => "CmdOrCtrl",
        "ctrl" | "control" => "Control",
        "shift" => "Shift",
        "alt" | "option" => "Alt",
        "super" | "win" | "windows" | "meta" => "Super",
        "space" | "spacebar" => "Space",
        "enter" | "return" => "Enter",
        "esc" | "escape" => "Escape",
        "capslock" | "caps" => "CapsLock",
        "tab" => "Tab",
        "backspace" | "bs" => "Backspace",
        "delete" | "del" => "Delete",
        "insert" | "ins" => "Insert",
        "home" => "Home",
        "end" => "End",
        "pageup" | "pgup" => "PageUp",
        "pagedown" | "pgdn" => "PageDown",
        "up" | "uparrow" => "Up",
        "down" | "downarrow" => "Down",
        "left" | "leftarrow" => "Left",
        "right" | "rightarrow" => "Right",
        "appskey" | "menu" => "AppsKey",
        "lcontrol" | "lctrl" => "LControl",
        "rcontrol" | "rctrl" => "RControl",
        "lshift" => "LShift",
        "rshift" => "RShift",
        "lalt" => "LAlt",
        "ralt" => "RAlt",
        "lsuper" | "lwin" => "LSuper",
        "rsuper" | "rwin" => "RSuper",
        "media_play_pause" | "mediaplaypause" => "Media_Play_Pause",
        "media_stop" | "mediastop" => "Media_Stop",
        "media_next" | "medianext" | "media_next_track" => "Media_Next",
        "media_prev" | "mediaprev" | "media_previous_track" => "Media_Prev",
        "volume_mute" | "volumemute" => "Volume_Mute",
        "volume_up" | "volumeup" => "Volume_Up",
        "volume_down" | "volumedown" => "Volume_Down",
        _ => {
            if let Some(number) = lower.strip_prefix('f').and_then(|v| v.parse::<u8>().ok()) {
                if (1..=24).contains(&number) {
                    return Ok(format!("F{number}"));
                }
            }
            if lower.len() == 1 {
                let ch = lower.chars().next().expect("single char");
                if ch.is_ascii_alphanumeric() {
                    return Ok(ch.to_ascii_uppercase().to_string());
                }
            }
            return Err(HotkeyBindingError::Invalid);
        }
    };
    Ok(normalized.to_owned())
}

fn parse_hex_u16(input: &str) -> Result<u16, HotkeyBindingError> {
    if input.is_empty() || input.len() > 4 || !input.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return Err(HotkeyBindingError::InvalidHexToken);
    }
    u16::from_str_radix(input, 16).map_err(|_| HotkeyBindingError::InvalidHexToken)
}

fn is_side_specific_modifier(token: &str) -> bool {
    matches!(
        token,
        "LControl" | "RControl" | "LShift" | "RShift" | "LAlt" | "RAlt" | "LSuper" | "RSuper"
    )
}

fn is_modifier_token(token: &str) -> bool {
    matches!(
        token,
        "Control"
            | "Shift"
            | "Alt"
            | "Super"
            | "CmdOrCtrl"
            | "LControl"
            | "RControl"
            | "LShift"
            | "RShift"
            | "LAlt"
            | "RAlt"
            | "LSuper"
            | "RSuper"
    )
}

fn is_media_key(token: &str) -> bool {
    matches!(
        token,
        "Media_Play_Pause"
            | "Media_Stop"
            | "Media_Next"
            | "Media_Prev"
            | "Volume_Mute"
            | "Volume_Up"
            | "Volume_Down"
    )
}

fn function_key_number(token: &str) -> Option<u8> {
    token.strip_prefix('F')?.parse().ok()
}

fn json_string(input: &str, key: &str) -> Option<String> {
    let marker = format!("\"{key}\"");
    let after_key = input.split(&marker).nth(1)?;
    let after_colon = after_key.split_once(':')?.1.trim_start();
    let after_quote = after_colon.strip_prefix('"')?;
    let end = after_quote.find('"')?;
    Some(
        after_quote[..end]
            .replace("\\\"", "\"")
            .replace("\\\\", "\\"),
    )
}

fn json_bool(input: &str, key: &str) -> Option<bool> {
    let value = json_raw_value(input, key)?;
    if value.starts_with("true") {
        Some(true)
    } else if value.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn json_u64(input: &str, key: &str) -> Option<u64> {
    let value = json_raw_value(input, key)?;
    value
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .ok()
}

fn json_raw_value<'a>(input: &'a str, key: &str) -> Option<&'a str> {
    let marker = format!("\"{key}\"");
    input
        .split(&marker)
        .nth(1)?
        .split_once(':')
        .map(|(_, value)| value.trim_start())
}

fn escape_json(input: &str) -> String {
    input.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    #[derive(Default)]
    struct MemoryApiKeyStore(RefCell<Option<String>>);

    impl ApiKeyStore for MemoryApiKeyStore {
        fn save_api_key(&self, api_key: &str) -> Result<(), StableErrorCode> {
            *self.0.borrow_mut() = Some(api_key.to_owned());
            Ok(())
        }

        fn load_api_key(&self) -> Result<Option<String>, StableErrorCode> {
            Ok(self.0.borrow().clone())
        }
    }

    #[test]
    fn defaults_match_mvp_configuration() {
        let settings = VoiceInputSettings::default();

        assert_eq!(settings.activation_mode, ActivationMode::PushToTalk);
        assert_eq!(settings.hotkey_binding.normalized, DEFAULT_HOTKEY);
        assert_eq!(settings.endpoint_base_url, DEFAULT_ENDPOINT_BASE_URL);
        assert_eq!(settings.model, DEFAULT_MODEL);
        assert!(!settings.custom_endpoint);
        assert_eq!(settings.path_preference, PathPreference::Batch);
        assert!(settings.partial_transcripts);
        assert_eq!(settings.output_mode, OutputMode::AutoInsert);
        // Recognition prompt is seeded with a Traditional-Chinese hint.
        assert_eq!(settings.prompt, DEFAULT_TRADITIONAL_CHINESE_PROMPT);
        assert!(!settings.profile.is_known());
    }

    #[test]
    fn settings_persist_without_api_key_plaintext() {
        let temp =
            std::env::temp_dir().join(format!("nyvox-settings-test-{}.json", std::process::id()));
        let store = PersistentSettingsStore::new(&temp);
        let settings = VoiceInputSettings {
            activation_mode: ActivationMode::Toggle,
            onboarding_complete: true,
            onboarding_dismissed: true,
            remote_disclosure_acknowledged: true,
            output_mode: OutputMode::ClipboardOnly,
            ..VoiceInputSettings::default()
        };

        store.save(&settings).unwrap();
        let raw = fs::read_to_string(&temp).unwrap();
        assert!(!raw.contains("sk-"));

        let loaded = store.load().unwrap().settings;
        assert_eq!(loaded.activation_mode, ActivationMode::Toggle);
        assert_eq!(loaded.hotkey_binding.normalized, DEFAULT_HOTKEY);
        assert!(loaded.onboarding_complete);
        assert!(loaded.onboarding_dismissed);
        assert!(loaded.remote_disclosure_acknowledged);
        assert_eq!(loaded.output_mode, OutputMode::ClipboardOnly);

        let _ = fs::remove_file(temp);
    }

    #[test]
    fn invalid_settings_fall_back_to_safe_defaults() {
        let result = VoiceInputSettings {
            hotkey: String::new(),
            endpoint_base_url: String::new(),
            model: String::new(),
            output_mode: OutputMode::PreviewFirst,
            capture_limits: CaptureLimitSettings {
                min_recording: Duration::from_secs(61),
                max_recording: Duration::from_secs(1),
                ..CaptureLimitSettings::default()
            },
            ..VoiceInputSettings::default()
        }
        .validate();

        assert_eq!(result.settings.hotkey, DEFAULT_HOTKEY);
        assert_eq!(result.settings.hotkey_binding.normalized, DEFAULT_HOTKEY);
        assert_eq!(result.settings.endpoint_base_url, DEFAULT_ENDPOINT_BASE_URL);
        assert_eq!(result.settings.model, DEFAULT_MODEL);
        assert_eq!(result.settings.output_mode, OutputMode::AutoInsert);
        assert!(result
            .issues
            .contains(&SettingsValidationIssue::InvalidHotkey));
        assert!(result
            .issues
            .contains(&SettingsValidationIssue::InvalidCaptureLimits));
    }

    #[test]
    fn realtime_shape_string_roundtrip() {
        for shape in [
            RealtimeShape::None,
            RealtimeShape::Continuous,
            RealtimeShape::ServerVad,
        ] {
            assert_eq!(RealtimeShape::from_str_lenient(shape.as_str()), shape);
        }
        assert_eq!(
            RealtimeShape::from_str_lenient("bogus"),
            RealtimeShape::None
        );
    }

    #[test]
    fn path_preference_string_roundtrip() {
        for pref in [
            PathPreference::Batch,
            PathPreference::Sse,
            PathPreference::Realtime,
        ] {
            assert_eq!(PathPreference::from_str_lenient(pref.as_str()), pref);
        }
        assert_eq!(
            PathPreference::from_str_lenient("robust"),
            PathPreference::Batch
        );
        assert_eq!(
            PathPreference::from_str_lenient("bogus"),
            PathPreference::Batch
        );
    }

    #[test]
    fn profile_path_selection_and_choice_visibility() {
        // Batch+SSE+realtime proven → concrete channel choices are offered.
        let both = EndpointProfile {
            resolved: true,
            batch_supported: true,
            sse_supported: true,
            realtime_supported: true,
            realtime_shape: RealtimeShape::ServerVad,
            has_batch_fallback: true,
            ..EndpointProfile::default()
        };
        assert_eq!(both.proven_path_count(), 3);
        assert!(both.offers_path_choice());
        assert!(both.supports_path(PathPreference::Batch));
        assert!(both.supports_path(PathPreference::Sse));
        assert!(both.supports_path(PathPreference::Realtime));
        assert!(!both.prefers_realtime(PathPreference::Batch));
        assert!(both.prefers_realtime(PathPreference::Realtime));

        // Batch-only → one path, no choice, never realtime.
        let batch_only = EndpointProfile {
            resolved: true,
            batch_supported: true,
            ..EndpointProfile::default()
        };
        assert_eq!(batch_only.proven_path_count(), 1);
        assert!(!batch_only.offers_path_choice());
        assert!(batch_only.supports_path(PathPreference::Batch));
        assert!(!batch_only.supports_path(PathPreference::Sse));
        assert!(!batch_only.prefers_realtime(PathPreference::Realtime));

        // Realtime-only → one path, no choice, only realtime.
        let realtime_only = EndpointProfile {
            resolved: true,
            realtime_supported: true,
            realtime_shape: RealtimeShape::Continuous,
            has_batch_fallback: false,
            ..EndpointProfile::default()
        };
        assert_eq!(realtime_only.proven_path_count(), 1);
        assert!(!realtime_only.offers_path_choice());
        assert!(!realtime_only.supports_path(PathPreference::Batch));
        assert!(realtime_only.supports_path(PathPreference::Realtime));
        assert_eq!(realtime_only.capability_label(), "realtime-only");
    }

    #[test]
    fn fresh_profile_is_stale_when_config_changes() {
        let mut settings = VoiceInputSettings {
            profile: EndpointProfile {
                resolved: true,
                realtime_supported: true,
                realtime_shape: RealtimeShape::Continuous,
                ..EndpointProfile::default()
            },
            ..VoiceInputSettings::default()
        };
        settings.profile.measured_endpoint = settings.endpoint_base_url.clone();
        settings.profile.measured_model = settings.model.clone();
        // Measured against the current endpoint/model → fresh.
        assert!(settings.profile_is_fresh());
        assert!(settings.fresh_profile().is_known());
        // Changing the model invalidates the persisted profile.
        settings.model = "different-model".to_owned();
        assert!(!settings.profile_is_fresh());
        assert!(!settings.fresh_profile().is_known());
    }

    #[test]
    fn new_fields_persist_and_reload() {
        let temp =
            std::env::temp_dir().join(format!("nyvox-settings-caps-{}.json", std::process::id()));
        let store = PersistentSettingsStore::new(&temp);
        let settings = VoiceInputSettings {
            prompt: "繁體中文".to_owned(),
            developer_mode: true,
            custom_endpoint: true,
            path_preference: PathPreference::Realtime,
            profile: EndpointProfile {
                resolved: true,
                batch_supported: false,
                sse_supported: false,
                realtime_supported: true,
                realtime_shape: RealtimeShape::Continuous,
                has_batch_fallback: false,
                opus_upload_supported: true,
                measured_endpoint: "https://api.openai.com/v1".to_owned(),
                measured_model: "gpt-realtime-whisper".to_owned(),
            },
            ..VoiceInputSettings::default()
        };

        store.save(&settings).unwrap();
        let loaded = store.load().unwrap().settings;

        assert_eq!(loaded.prompt, "繁體中文");
        assert!(loaded.developer_mode);
        assert!(loaded.custom_endpoint);
        assert_eq!(loaded.path_preference, PathPreference::Realtime);
        assert!(loaded.profile.resolved);
        assert!(loaded.profile.realtime_supported);
        assert!(!loaded.profile.batch_supported);
        assert_eq!(loaded.profile.realtime_shape, RealtimeShape::Continuous);
        assert!(!loaded.profile.has_batch_fallback);
        assert!(loaded.profile.opus_upload_supported);
        assert_eq!(loaded.profile.measured_model, "gpt-realtime-whisper");

        let _ = fs::remove_file(temp);
    }

    #[test]
    fn older_settings_without_new_fields_parse_with_defaults_and_stale_profile() {
        // A settings file predating this change: no channel preference, profile
        // fields, or prompt. It must parse with safe defaults and a stale
        // (unresolved) profile.
        let json = r#"{
  "activation_mode": "push-to-talk",
  "hotkey": "CmdOrCtrl+Shift+Space",
  "language": "mixed-zh-en",
  "endpoint_base_url": "https://api.openai.com/v1",
  "model": "gpt-4o-mini-transcribe",
  "realtime_model": "gpt-realtime-whisper",
  "backend": "openai-compatible",
  "partial_transcripts": true,
  "output_mode": "auto-insert",
  "onboarding_complete": true,
  "onboarding_dismissed": false,
  "remote_disclosure_acknowledged": true,
  "min_recording_ms": 300,
  "max_recording_ms": 60000,
  "pre_roll_ms": 200,
  "post_roll_ms": 300,
  "detected_capability": "realtime",
  "capability_endpoint": "https://api.openai.com/v1",
  "capability_model": "gpt-4o-mini-transcribe"
}"#;

        let loaded = SettingsFile::from_json(json).unwrap().into_settings();

        assert_eq!(loaded.model, "gpt-4o-mini-transcribe");
        assert_eq!(loaded.path_preference, PathPreference::Batch);
        // No saved prompt → seeded TC hint.
        assert_eq!(loaded.prompt, DEFAULT_TRADITIONAL_CHINESE_PROMPT);
        // No profile fields → unresolved/stale, re-resolved on next connect.
        assert!(!loaded.profile.is_known());
        assert!(!loaded.profile_is_fresh());
    }

    #[test]
    fn formatting_defaults_follow_locale() {
        use crate::post_processing::OutputScript;
        assert_eq!(
            formatting_defaults_for_locale("zh-TW"),
            (OutputScript::Traditional, true)
        );
        assert_eq!(
            formatting_defaults_for_locale("zh-CN"),
            (OutputScript::Simplified, true)
        );
        assert_eq!(
            formatting_defaults_for_locale("ja"),
            (OutputScript::Off, false)
        );
        // Korean is CJK in product positioning but not a Chinese formatting
        // locale: defaults stay pass-through (no script conversion / spacing).
        assert_eq!(
            formatting_defaults_for_locale("ko"),
            (OutputScript::Off, false)
        );
        assert_eq!(
            formatting_defaults_for_locale("ko-KR"),
            (OutputScript::Off, false)
        );
        assert_eq!(
            formatting_defaults_for_locale("en"),
            (OutputScript::Off, false)
        );
        assert_eq!(
            formatting_defaults_for_locale("system"),
            (OutputScript::Traditional, true)
        );
    }

    #[test]
    fn korean_locale_persists_and_unsupported_normalizes() {
        // `ko` is a supported locale and survives a save/normalize round trip.
        assert!(SUPPORTED_LOCALES.contains(&"ko"));
        assert_eq!(normalize_locale("ko"), "ko");
        // The sentinel and other supported tags are preserved.
        assert_eq!(normalize_locale("system"), DEFAULT_LOCALE);
        assert_eq!(normalize_locale("ja"), "ja");
        // Corrupt / unsupported values fall back to the OS-following sentinel
        // rather than erroring (OS variants like `ko-KR` are resolved in the UI
        // and native layers, not stored verbatim).
        assert_eq!(normalize_locale("ko-KR"), DEFAULT_LOCALE);
        assert_eq!(normalize_locale("xx-YY"), DEFAULT_LOCALE);
        assert_eq!(normalize_locale(""), DEFAULT_LOCALE);
    }

    #[test]
    fn theme_persists_and_unsupported_normalizes() {
        // Supported themes survive normalization unchanged.
        assert_eq!(normalize_theme("system"), "system");
        assert_eq!(normalize_theme("light"), "light");
        assert_eq!(normalize_theme("dark"), "dark");
        // Corrupt / unknown values fall back to the OS-following sentinel.
        assert_eq!(normalize_theme("midnight"), DEFAULT_THEME);
        assert_eq!(normalize_theme(""), DEFAULT_THEME);

        // The theme preference round-trips through the settings store as a
        // non-secret field in settings.json (never the credential store).
        let temp = std::env::temp_dir().join(format!("nyvox-theme-{}.json", std::process::id()));
        let store = PersistentSettingsStore::new(&temp);
        let settings = VoiceInputSettings {
            theme: "light".to_owned(),
            ..VoiceInputSettings::default()
        };
        store.save(&settings).unwrap();
        let on_disk = fs::read_to_string(&temp).unwrap();
        assert!(on_disk.contains("\"theme\": \"light\""));
        let loaded = store.load().unwrap().settings;
        assert_eq!(loaded.theme, "light");
        let _ = fs::remove_file(&temp);
    }

    #[test]
    fn older_settings_without_theme_default_to_system() {
        // A settings file written before the theme field existed loads as
        // "system" (follow OS) rather than failing to parse.
        let json = r#"{
  "activation_mode": "push-to-talk",
  "hotkey": "CmdOrCtrl+Shift+Space",
  "language": "mixed-zh-en",
  "locale": "en",
  "endpoint_base_url": "https://api.openai.com/v1",
  "model": "gpt-4o-mini-transcribe",
  "partial_transcripts": true,
  "output_mode": "auto-insert",
  "onboarding_complete": true,
  "onboarding_dismissed": false,
  "remote_disclosure_acknowledged": true,
  "launch_at_login": false,
  "listening_paused": false,
  "min_recording_ms": 350,
  "max_recording_ms": 60000,
  "pre_roll_ms": 250,
  "post_roll_ms": 250
}"#;
        let loaded = SettingsFile::from_json(json).unwrap().into_settings();
        assert_eq!(loaded.theme, DEFAULT_THEME);
    }

    #[test]
    fn older_settings_with_korean_locale_keep_formatting_off() {
        // An older settings file with Korean as the active locale and no
        // output-formatting fields must default to pass-through: no Chinese
        // script conversion, auto-spacing, or punctuation-width changes.
        let json = r#"{
  "activation_mode": "push-to-talk",
  "hotkey": "CmdOrCtrl+Shift+Space",
  "language": "mixed-zh-en",
  "locale": "ko",
  "endpoint_base_url": "https://api.openai.com/v1",
  "model": "gpt-4o-mini-transcribe",
  "partial_transcripts": true,
  "output_mode": "auto-insert",
  "onboarding_complete": true,
  "remote_disclosure_acknowledged": true,
  "min_recording_ms": 300,
  "max_recording_ms": 60000,
  "pre_roll_ms": 200,
  "post_roll_ms": 300
}"#;

        let loaded = SettingsFile::from_json(json).unwrap().into_settings();

        assert_eq!(loaded.locale, "ko");
        assert_eq!(loaded.output_script, OutputScript::Off);
        assert!(!loaded.auto_spacing);
        assert_eq!(loaded.punctuation_width, PunctuationWidth::Off);
        // No hidden Korean prompt is seeded: the prompt default is the clearable
        // Traditional-Chinese hint regardless of locale, and carries no Hangul.
        assert_eq!(loaded.prompt, DEFAULT_TRADITIONAL_CHINESE_PROMPT);
        assert!(!loaded
            .prompt
            .chars()
            .any(|c| ('\u{AC00}'..='\u{D7AF}').contains(&c)));
    }

    #[test]
    fn korean_user_can_opt_into_chinese_formatting() {
        // A Korean-locale user who explicitly enables Chinese formatting keeps
        // that choice — the locale does not block the explicit setting.
        let json = r#"{
  "activation_mode": "push-to-talk",
  "hotkey": "CmdOrCtrl+Shift+Space",
  "language": "mixed-zh-en",
  "locale": "ko",
  "endpoint_base_url": "https://api.openai.com/v1",
  "model": "gpt-4o-mini-transcribe",
  "partial_transcripts": true,
  "output_mode": "auto-insert",
  "output_script": "traditional",
  "auto_spacing": true,
  "punctuation_width": "full-width",
  "onboarding_complete": true,
  "remote_disclosure_acknowledged": true,
  "min_recording_ms": 300,
  "max_recording_ms": 60000,
  "pre_roll_ms": 200,
  "post_roll_ms": 300
}"#;

        let loaded = SettingsFile::from_json(json).unwrap().into_settings();

        assert_eq!(loaded.locale, "ko");
        assert_eq!(loaded.output_script, OutputScript::Traditional);
        assert!(loaded.auto_spacing);
        assert_eq!(loaded.punctuation_width, PunctuationWidth::FullWidth);
    }

    #[test]
    fn share_active_window_title_defaults_off_and_round_trips() {
        // Opt-in privacy default.
        assert!(!VoiceInputSettings::default().share_active_window_title);

        // Older settings file without the field → off (safe default).
        let json = r#"{
  "activation_mode": "push-to-talk",
  "hotkey": "CmdOrCtrl+Shift+Space",
  "language": "mixed-zh-en",
  "endpoint_base_url": "https://api.openai.com/v1",
  "model": "gpt-4o-mini-transcribe",
  "partial_transcripts": true,
  "output_mode": "auto-insert",
  "onboarding_complete": true,
  "remote_disclosure_acknowledged": true,
  "min_recording_ms": 300,
  "max_recording_ms": 60000,
  "pre_roll_ms": 200,
  "post_roll_ms": 300
}"#;
        let loaded = SettingsFile::from_json(json).unwrap().into_settings();
        assert!(!loaded.share_active_window_title);

        // Explicit opt-in round-trips through to_json/from_json.
        let enabled = VoiceInputSettings {
            share_active_window_title: true,
            ..VoiceInputSettings::default()
        };
        let reloaded = SettingsFile::from_json(&SettingsFile::from(&enabled).to_json())
            .unwrap()
            .into_settings();
        assert!(reloaded.share_active_window_title);
    }

    #[test]
    fn keychain_unavailable_refuses_to_persist_key() {
        assert_eq!(
            KeychainUnavailableStore.save_api_key("sk-test"),
            Err(StableErrorCode::CredentialStorageUnavailable)
        );
    }

    #[test]
    fn hotkey_binding_normalizes_standard_chord() {
        let binding = HotkeyBinding::parse("ctrl + shift + space").unwrap();

        assert_eq!(binding.normalized, "Control+Shift+Space");
        assert_eq!(binding.backend_preference, HotkeyBackendPreference::Auto);
        assert!(!binding.custom_combination);
    }

    #[test]
    fn hotkey_binding_supports_special_and_side_specific_keys() {
        let bare = HotkeyBinding::parse("RControl").unwrap();
        let win = HotkeyBinding::parse("Win").unwrap();
        let f13 = HotkeyBinding::parse("F13").unwrap();
        let caps = HotkeyBinding::parse("CapsLock+A").unwrap();
        let side = HotkeyBinding::parse("LControl & Space").unwrap();

        assert_eq!(bare.normalized, "RControl");
        assert_eq!(bare.backend_preference, HotkeyBackendPreference::LowLevel);
        assert_eq!(win.normalized, "Super");
        assert_eq!(win.backend_preference, HotkeyBackendPreference::LowLevel);
        assert_eq!(f13.normalized, "F13");
        assert_eq!(f13.backend_preference, HotkeyBackendPreference::LowLevel);
        assert_eq!(caps.normalized, "CapsLock+A");
        assert_eq!(caps.backend_preference, HotkeyBackendPreference::LowLevel);
        assert_eq!(side.normalized, "LControl & Space");
        assert!(side.custom_combination);
        assert_eq!(side.backend_preference, HotkeyBackendPreference::LowLevel);
    }

    #[test]
    fn hotkey_binding_supports_vk_and_scan_code_tokens() {
        let vk = HotkeyBinding::parse("vkff").unwrap();
        let sc = HotkeyBinding::parse("sc123").unwrap();

        assert_eq!(vk.normalized, "vkFF");
        assert_eq!(sc.normalized, "sc123");
        assert_eq!(vk.keys[0].kind, HotkeyKeyKind::VirtualKey(0xFF));
        assert_eq!(sc.keys[0].kind, HotkeyKeyKind::ScanCode(0x123));
    }

    #[test]
    fn settings_file_migrates_legacy_hotkey_to_binding() {
        let raw = r#"{
  "activation_mode": "push-to-talk",
  "hotkey": "Ctrl+Shift+Space",
  "language": "mixed-zh-en",
  "endpoint_base_url": "https://api.openai.com/v1",
  "model": "gpt-4o-mini-transcribe",
  "backend": "openai-compatible",
  "partial_transcripts": true,
  "output_mode": "auto-insert",
  "onboarding_complete": false,
  "remote_disclosure_acknowledged": false,
  "min_recording_ms": 300,
  "max_recording_ms": 60000,
  "pre_roll_ms": 200,
  "post_roll_ms": 300
}"#;

        let settings = SettingsFile::from_json(raw)
            .unwrap()
            .into_settings()
            .validate()
            .settings;

        assert_eq!(settings.hotkey_binding.normalized, "Control+Shift+Space");
        assert_eq!(settings.hotkey, "Control+Shift+Space");
    }

    #[test]
    fn api_key_store_loads_keychain_credential_without_plain_settings() {
        let store = MemoryApiKeyStore::default();
        store.save_api_key("sk-test").unwrap();

        let credential = load_api_key_with_env_override(&store).unwrap().unwrap();

        assert_eq!(credential.value, "sk-test");
        assert_eq!(credential.source, CredentialSource::Keychain);
    }
}
