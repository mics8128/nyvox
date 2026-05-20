use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::insertion::OutputMode;
use crate::types::{LanguagePreference, StableErrorCode};

const DEFAULT_ENDPOINT_BASE_URL: &str = "https://api.openai.com/v1";
const DEFAULT_MODEL: &str = "gpt-4o-mini-transcribe";
/// Fast, cheap catalog transcription model used to recover realtime-only
/// primaries (e.g. `gpt-realtime-whisper`) over the batch path.
pub const DEFAULT_FALLBACK_MODEL: &str = "gpt-4o-mini-transcribe";
const DEFAULT_HOTKEY: &str = "CmdOrCtrl+Shift+Space";
const ENV_API_KEY: &str = "NYVOX_API_KEY";
/// Seeded recognition prompt. `language=zh` returns Simplified across the OpenAI
/// transcription models, so the default prompt steers Traditional output. Empty
/// (after the user clears it) sends no prompt.
pub const DEFAULT_TRADITIONAL_CHINESE_PROMPT: &str = "請以繁體中文輸出。";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceInputSettings {
    pub activation_mode: ActivationMode,
    pub hotkey: String,
    pub language: LanguagePreference,
    pub endpoint_base_url: String,
    /// Primary recognition model (realtime when the profile proves it; otherwise
    /// the batch/SSE model). Chosen from the catalog/discovery dropdown.
    pub model: String,
    /// Separate batch-fallback model used when the primary model has no batch
    /// path so a dropped realtime session can still recover.
    pub fallback_model: String,
    /// Whether the endpoint is the default OpenAI endpoint or a user-set custom
    /// one. v1 has no provider catalog; this is a lightweight escape hatch.
    pub custom_endpoint: bool,
    /// Experience preference: robust batch+SSE (default) vs realtime. Only acted
    /// on when the profile proves more than one path.
    pub path_preference: PathPreference,
    pub partial_transcripts: bool,
    pub output_mode: OutputMode,
    pub onboarding_complete: bool,
    pub onboarding_dismissed: bool,
    pub remote_disclosure_acknowledged: bool,
    pub capture_limits: CaptureLimitSettings,
    /// Free-text recognition prompt sent to the provider. Language guidance is
    /// expressed here (seeded with a Traditional-Chinese hint); empty sends no
    /// prompt.
    pub prompt: String,
    /// Reveals advanced diagnostics / implementation-detail UI when true.
    pub developer_mode: bool,
    /// Resolved endpoint profile (supported paths + realtime session shape +
    /// batch-fallback availability) and the endpoint/model it was measured
    /// against. Used to pick the recognition path without re-resolving every
    /// session.
    pub profile: EndpointProfile,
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

/// Experience-framed recognition path preference. `Robust` → batch+SSE (default,
/// one clean final, fast, has a fallback). `Realtime` → realtime streaming.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PathPreference {
    #[default]
    Robust,
    Realtime,
}

impl PathPreference {
    pub fn as_str(&self) -> &'static str {
        match self {
            PathPreference::Robust => "robust",
            PathPreference::Realtime => "realtime",
        }
    }

    pub fn from_str_lenient(value: &str) -> Self {
        match value {
            "realtime" => PathPreference::Realtime,
            _ => PathPreference::Robust,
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

    /// How many usable recognition paths the profile proves. batch+SSE counts as
    /// one robust path; realtime counts as the other. Used to decide whether to
    /// offer the path-preference control.
    pub fn proven_path_count(&self) -> usize {
        let robust = self.batch_supported;
        let realtime = self.realtime_supported;
        usize::from(robust) + usize::from(realtime)
    }

    /// True only when both the robust (batch/SSE) and realtime paths are proven,
    /// i.e. the user has a meaningful choice to make.
    pub fn offers_path_choice(&self) -> bool {
        self.batch_supported && self.realtime_supported
    }

    /// True when the realtime path should be driven for this profile under the
    /// given preference. Realtime is used when proven and either preferred or the
    /// only proven path; the robust batch path is the default otherwise.
    pub fn prefers_realtime(&self, preference: PathPreference) -> bool {
        if !self.realtime_supported {
            return false;
        }
        if !self.batch_supported {
            // Realtime-only model: realtime is the only path.
            return true;
        }
        matches!(preference, PathPreference::Realtime)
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

        if settings.endpoint_base_url.trim().is_empty() {
            issues.push(SettingsValidationIssue::InvalidEndpointBaseUrl);
            settings.endpoint_base_url = defaults.endpoint_base_url;
        }

        if settings.model.trim().is_empty() {
            issues.push(SettingsValidationIssue::InvalidModel);
            settings.model = defaults.model;
        }

        if settings.fallback_model.trim().is_empty() {
            issues.push(SettingsValidationIssue::InvalidFallbackModel);
            settings.fallback_model = defaults.fallback_model;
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
            language: LanguagePreference::MixedTraditionalChineseEnglish,
            endpoint_base_url: DEFAULT_ENDPOINT_BASE_URL.to_owned(),
            model: DEFAULT_MODEL.to_owned(),
            fallback_model: DEFAULT_FALLBACK_MODEL.to_owned(),
            custom_endpoint: false,
            path_preference: PathPreference::Robust,
            partial_transcripts: true,
            output_mode: OutputMode::AutoInsert,
            onboarding_complete: false,
            onboarding_dismissed: false,
            remote_disclosure_acknowledged: false,
            capture_limits: CaptureLimitSettings::default(),
            prompt: DEFAULT_TRADITIONAL_CHINESE_PROMPT.to_owned(),
            developer_mode: false,
            profile: EndpointProfile::unknown(),
        }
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
pub struct SettingsValidationResult {
    pub settings: VoiceInputSettings,
    pub issues: Vec<SettingsValidationIssue>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingsValidationIssue {
    InvalidHotkey,
    InvalidEndpointBaseUrl,
    InvalidModel,
    InvalidFallbackModel,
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
    language: String,
    endpoint_base_url: String,
    model: String,
    fallback_model: String,
    custom_endpoint: bool,
    path_preference: String,
    partial_transcripts: bool,
    output_mode: String,
    onboarding_complete: bool,
    onboarding_dismissed: bool,
    remote_disclosure_acknowledged: bool,
    min_recording_ms: u64,
    max_recording_ms: u64,
    pre_roll_ms: u64,
    post_roll_ms: u64,
    prompt: String,
    developer_mode: bool,
    profile_resolved: bool,
    profile_batch_supported: bool,
    profile_sse_supported: bool,
    profile_realtime_supported: bool,
    profile_realtime_shape: String,
    profile_has_batch_fallback: bool,
    profile_measured_endpoint: String,
    profile_measured_model: String,
}

impl SettingsFile {
    fn into_settings(self) -> VoiceInputSettings {
        VoiceInputSettings {
            activation_mode: parse_activation_mode(&self.activation_mode),
            hotkey: self.hotkey,
            language: parse_language(&self.language),
            endpoint_base_url: self.endpoint_base_url,
            model: self.model,
            fallback_model: self.fallback_model,
            custom_endpoint: self.custom_endpoint,
            path_preference: PathPreference::from_str_lenient(&self.path_preference),
            partial_transcripts: self.partial_transcripts,
            output_mode: parse_output_mode(&self.output_mode),
            onboarding_complete: self.onboarding_complete,
            onboarding_dismissed: self.onboarding_dismissed,
            remote_disclosure_acknowledged: self.remote_disclosure_acknowledged,
            capture_limits: CaptureLimitSettings {
                min_recording: Duration::from_millis(self.min_recording_ms),
                max_recording: Duration::from_millis(self.max_recording_ms),
                pre_roll: Duration::from_millis(self.pre_roll_ms),
                post_roll: Duration::from_millis(self.post_roll_ms),
            },
            prompt: self.prompt,
            developer_mode: self.developer_mode,
            profile: EndpointProfile {
                resolved: self.profile_resolved,
                batch_supported: self.profile_batch_supported,
                sse_supported: self.profile_sse_supported,
                realtime_supported: self.profile_realtime_supported,
                realtime_shape: RealtimeShape::from_str_lenient(&self.profile_realtime_shape),
                has_batch_fallback: self.profile_has_batch_fallback,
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
                "  \"language\": \"{}\",\n",
                "  \"endpoint_base_url\": \"{}\",\n",
                "  \"model\": \"{}\",\n",
                "  \"fallback_model\": \"{}\",\n",
                "  \"custom_endpoint\": {},\n",
                "  \"path_preference\": \"{}\",\n",
                "  \"partial_transcripts\": {},\n",
                "  \"output_mode\": \"{}\",\n",
                "  \"onboarding_complete\": {},\n",
                "  \"onboarding_dismissed\": {},\n",
                "  \"remote_disclosure_acknowledged\": {},\n",
                "  \"min_recording_ms\": {},\n",
                "  \"max_recording_ms\": {},\n",
                "  \"pre_roll_ms\": {},\n",
                "  \"post_roll_ms\": {},\n",
                "  \"prompt\": \"{}\",\n",
                "  \"developer_mode\": {},\n",
                "  \"profile_resolved\": {},\n",
                "  \"profile_batch_supported\": {},\n",
                "  \"profile_sse_supported\": {},\n",
                "  \"profile_realtime_supported\": {},\n",
                "  \"profile_realtime_shape\": \"{}\",\n",
                "  \"profile_has_batch_fallback\": {},\n",
                "  \"profile_measured_endpoint\": \"{}\",\n",
                "  \"profile_measured_model\": \"{}\"\n",
                "}}\n"
            ),
            escape_json(&self.activation_mode),
            escape_json(&self.hotkey),
            escape_json(&self.language),
            escape_json(&self.endpoint_base_url),
            escape_json(&self.model),
            escape_json(&self.fallback_model),
            self.custom_endpoint,
            escape_json(&self.path_preference),
            self.partial_transcripts,
            escape_json(&self.output_mode),
            self.onboarding_complete,
            self.onboarding_dismissed,
            self.remote_disclosure_acknowledged,
            self.min_recording_ms,
            self.max_recording_ms,
            self.pre_roll_ms,
            self.post_roll_ms,
            escape_json(&self.prompt),
            self.developer_mode,
            self.profile_resolved,
            self.profile_batch_supported,
            self.profile_sse_supported,
            self.profile_realtime_supported,
            escape_json(&self.profile_realtime_shape),
            self.profile_has_batch_fallback,
            escape_json(&self.profile_measured_endpoint),
            escape_json(&self.profile_measured_model),
        )
    }

    fn from_json(input: &str) -> Option<Self> {
        Some(Self {
            activation_mode: json_string(input, "activation_mode")?,
            hotkey: json_string(input, "hotkey")?,
            language: json_string(input, "language")?,
            endpoint_base_url: json_string(input, "endpoint_base_url")?,
            model: json_string(input, "model")?,
            partial_transcripts: json_bool(input, "partial_transcripts")?,
            output_mode: json_string(input, "output_mode")?,
            onboarding_complete: json_bool(input, "onboarding_complete")?,
            onboarding_dismissed: json_bool(input, "onboarding_dismissed").unwrap_or(false),
            remote_disclosure_acknowledged: json_bool(input, "remote_disclosure_acknowledged")?,
            min_recording_ms: json_u64(input, "min_recording_ms")?,
            max_recording_ms: json_u64(input, "max_recording_ms")?,
            pre_roll_ms: json_u64(input, "pre_roll_ms")?,
            post_roll_ms: json_u64(input, "post_roll_ms")?,
            // New fields default for backward compatibility with older settings.json.
            // An older file without a saved prompt is seeded with the TC hint.
            fallback_model: json_string(input, "fallback_model")
                .unwrap_or_else(|| DEFAULT_FALLBACK_MODEL.to_owned()),
            custom_endpoint: json_bool(input, "custom_endpoint").unwrap_or(false),
            path_preference: json_string(input, "path_preference")
                .unwrap_or_else(|| "robust".to_owned()),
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
            profile_measured_endpoint: json_string(input, "profile_measured_endpoint")
                .unwrap_or_default(),
            profile_measured_model: json_string(input, "profile_measured_model").unwrap_or_default(),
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
            language: match settings.language {
                LanguagePreference::TraditionalChinese => "zh-TW",
                LanguagePreference::English => "en",
                LanguagePreference::MixedTraditionalChineseEnglish => "mixed-zh-en",
                LanguagePreference::Auto => "auto",
            }
            .to_owned(),
            endpoint_base_url: settings.endpoint_base_url.clone(),
            model: settings.model.clone(),
            fallback_model: settings.fallback_model.clone(),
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
            min_recording_ms: settings.capture_limits.min_recording.as_millis() as u64,
            max_recording_ms: settings.capture_limits.max_recording.as_millis() as u64,
            pre_roll_ms: settings.capture_limits.pre_roll.as_millis() as u64,
            post_roll_ms: settings.capture_limits.post_roll.as_millis() as u64,
            prompt: settings.prompt.clone(),
            developer_mode: settings.developer_mode,
            profile_resolved: settings.profile.resolved,
            profile_batch_supported: settings.profile.batch_supported,
            profile_sse_supported: settings.profile.sse_supported,
            profile_realtime_supported: settings.profile.realtime_supported,
            profile_realtime_shape: settings.profile.realtime_shape.as_str().to_owned(),
            profile_has_batch_fallback: settings.profile.has_batch_fallback,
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

fn parse_output_mode(value: &str) -> OutputMode {
    match value {
        "clipboard-only" => OutputMode::ClipboardOnly,
        "preview-first" => OutputMode::PreviewFirst,
        _ => OutputMode::AutoInsert,
    }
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
        assert_eq!(settings.endpoint_base_url, DEFAULT_ENDPOINT_BASE_URL);
        assert_eq!(settings.model, DEFAULT_MODEL);
        assert_eq!(settings.fallback_model, DEFAULT_FALLBACK_MODEL);
        assert!(!settings.custom_endpoint);
        assert_eq!(settings.path_preference, PathPreference::Robust);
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
        assert_eq!(RealtimeShape::from_str_lenient("bogus"), RealtimeShape::None);
    }

    #[test]
    fn path_preference_string_roundtrip() {
        for pref in [PathPreference::Robust, PathPreference::Realtime] {
            assert_eq!(PathPreference::from_str_lenient(pref.as_str()), pref);
        }
        assert_eq!(
            PathPreference::from_str_lenient("bogus"),
            PathPreference::Robust
        );
    }

    #[test]
    fn profile_path_selection_and_choice_visibility() {
        // Batch+SSE+realtime proven → both paths, choice offered, default robust.
        let both = EndpointProfile {
            resolved: true,
            batch_supported: true,
            sse_supported: true,
            realtime_supported: true,
            realtime_shape: RealtimeShape::ServerVad,
            has_batch_fallback: true,
            ..EndpointProfile::default()
        };
        assert_eq!(both.proven_path_count(), 2);
        assert!(both.offers_path_choice());
        assert!(!both.prefers_realtime(PathPreference::Robust));
        assert!(both.prefers_realtime(PathPreference::Realtime));

        // Batch-only → one path, no choice, never realtime.
        let batch_only = EndpointProfile {
            resolved: true,
            batch_supported: true,
            ..EndpointProfile::default()
        };
        assert_eq!(batch_only.proven_path_count(), 1);
        assert!(!batch_only.offers_path_choice());
        assert!(!batch_only.prefers_realtime(PathPreference::Realtime));

        // Realtime-only → one path, no choice, always realtime, no batch fallback.
        let realtime_only = EndpointProfile {
            resolved: true,
            realtime_supported: true,
            realtime_shape: RealtimeShape::Continuous,
            has_batch_fallback: false,
            ..EndpointProfile::default()
        };
        assert_eq!(realtime_only.proven_path_count(), 1);
        assert!(!realtime_only.offers_path_choice());
        assert!(realtime_only.prefers_realtime(PathPreference::Robust));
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
            fallback_model: "gpt-4o-mini-transcribe".to_owned(),
            custom_endpoint: true,
            path_preference: PathPreference::Realtime,
            profile: EndpointProfile {
                resolved: true,
                batch_supported: false,
                sse_supported: false,
                realtime_supported: true,
                realtime_shape: RealtimeShape::Continuous,
                has_batch_fallback: false,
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
        assert_eq!(loaded.profile.measured_model, "gpt-realtime-whisper");

        let _ = fs::remove_file(temp);
    }

    #[test]
    fn older_settings_without_new_fields_parse_with_defaults_and_stale_profile() {
        // A settings file predating this change: no fallback_model, path
        // preference, profile fields, or prompt. It must parse with safe
        // defaults and a stale (unresolved) profile.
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
        // Removed single-field roles default safely.
        assert_eq!(loaded.fallback_model, DEFAULT_FALLBACK_MODEL);
        assert_eq!(loaded.path_preference, PathPreference::Robust);
        // No saved prompt → seeded TC hint.
        assert_eq!(loaded.prompt, DEFAULT_TRADITIONAL_CHINESE_PROMPT);
        // No profile fields → unresolved/stale, re-resolved on next connect.
        assert!(!loaded.profile.is_known());
        assert!(!loaded.profile_is_fresh());
    }

    #[test]
    fn keychain_unavailable_refuses_to_persist_key() {
        assert_eq!(
            KeychainUnavailableStore.save_api_key("sk-test"),
            Err(StableErrorCode::CredentialStorageUnavailable)
        );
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
