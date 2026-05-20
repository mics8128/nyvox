use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::insertion::OutputMode;
use crate::types::{LanguagePreference, StableErrorCode};

const DEFAULT_ENDPOINT_BASE_URL: &str = "https://api.openai.com/v1";
const DEFAULT_MODEL: &str = "gpt-4o-mini-transcribe";
const DEFAULT_HOTKEY: &str = "CmdOrCtrl+Shift+Space";
const ENV_API_KEY: &str = "NYVOX_API_KEY";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceInputSettings {
    pub activation_mode: ActivationMode,
    pub hotkey: String,
    pub language: LanguagePreference,
    pub endpoint_base_url: String,
    pub model: String,
    /// Optional realtime transcription model. Empty means mirror `model`.
    pub realtime_model: String,
    pub backend: RecognitionBackendSelection,
    pub partial_transcripts: bool,
    pub output_mode: OutputMode,
    pub onboarding_complete: bool,
    pub onboarding_dismissed: bool,
    pub remote_disclosure_acknowledged: bool,
    pub capture_limits: CaptureLimitSettings,
    /// Free-text recognition prompt sent to the provider. Language guidance is
    /// expressed here (seeded via the UI placeholder); empty sends no prompt.
    pub prompt: String,
    /// Reveals advanced diagnostics / implementation-detail UI when true.
    pub developer_mode: bool,
    /// Last capability scan result and the endpoint/model it was measured against.
    /// Used to pick the recognition path without re-probing every session.
    pub detected_capability: DetectedCapability,
    pub capability_endpoint: String,
    pub capability_model: String,
}

impl VoiceInputSettings {
    /// The capability to act on for the *current* endpoint/model: the persisted
    /// value if it was measured against them, otherwise `Unknown` (stale).
    pub fn fresh_capability(&self) -> DetectedCapability {
        if self.capability_endpoint == self.endpoint_base_url
            && self.capability_model == self.capability_model_key()
        {
            self.detected_capability
        } else {
            DetectedCapability::Unknown
        }
    }

    pub fn resolved_realtime_model(&self) -> String {
        let realtime_model = self.realtime_model.trim();
        if realtime_model.is_empty() {
            self.model.clone()
        } else {
            realtime_model.to_owned()
        }
    }

    pub fn capability_model_key(&self) -> String {
        format!("{}|{}", self.model, self.resolved_realtime_model())
    }
}

/// Persisted recognition-capability verdict from the unified endpoint scan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DetectedCapability {
    #[default]
    Unknown,
    BatchOnly,
    BatchSse,
    Realtime,
}

impl DetectedCapability {
    pub fn as_str(&self) -> &'static str {
        match self {
            DetectedCapability::Unknown => "unknown",
            DetectedCapability::BatchOnly => "batch-only",
            DetectedCapability::BatchSse => "batch+sse",
            DetectedCapability::Realtime => "realtime",
        }
    }

    pub fn from_str_lenient(value: &str) -> Self {
        match value {
            "batch-only" => DetectedCapability::BatchOnly,
            "batch+sse" => DetectedCapability::BatchSse,
            "realtime" => DetectedCapability::Realtime,
            _ => DetectedCapability::Unknown,
        }
    }

    /// True when the realtime streaming path should be used for dictation.
    pub fn prefers_realtime(&self) -> bool {
        matches!(self, DetectedCapability::Realtime)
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
            realtime_model: String::new(),
            backend: RecognitionBackendSelection::OpenAiCompatible,
            partial_transcripts: true,
            output_mode: OutputMode::AutoInsert,
            onboarding_complete: false,
            onboarding_dismissed: false,
            remote_disclosure_acknowledged: false,
            capture_limits: CaptureLimitSettings::default(),
            prompt: String::new(),
            developer_mode: false,
            detected_capability: DetectedCapability::Unknown,
            capability_endpoint: String::new(),
            capability_model: String::new(),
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecognitionBackendSelection {
    OpenAiCompatible,
    LocalFuture,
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
    language: String,
    endpoint_base_url: String,
    model: String,
    realtime_model: String,
    backend: String,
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
    detected_capability: String,
    capability_endpoint: String,
    capability_model: String,
}

impl SettingsFile {
    fn into_settings(self) -> VoiceInputSettings {
        VoiceInputSettings {
            activation_mode: parse_activation_mode(&self.activation_mode),
            hotkey: self.hotkey,
            language: parse_language(&self.language),
            endpoint_base_url: self.endpoint_base_url,
            model: self.model,
            realtime_model: self.realtime_model,
            backend: parse_backend(&self.backend),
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
            detected_capability: DetectedCapability::from_str_lenient(&self.detected_capability),
            capability_endpoint: self.capability_endpoint,
            capability_model: self.capability_model,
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
                "  \"realtime_model\": \"{}\",\n",
                "  \"backend\": \"{}\",\n",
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
                "  \"detected_capability\": \"{}\",\n",
                "  \"capability_endpoint\": \"{}\",\n",
                "  \"capability_model\": \"{}\"\n",
                "}}\n"
            ),
            escape_json(&self.activation_mode),
            escape_json(&self.hotkey),
            escape_json(&self.language),
            escape_json(&self.endpoint_base_url),
            escape_json(&self.model),
            escape_json(&self.realtime_model),
            escape_json(&self.backend),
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
            escape_json(&self.detected_capability),
            escape_json(&self.capability_endpoint),
            escape_json(&self.capability_model),
        )
    }

    fn from_json(input: &str) -> Option<Self> {
        Some(Self {
            activation_mode: json_string(input, "activation_mode")?,
            hotkey: json_string(input, "hotkey")?,
            language: json_string(input, "language")?,
            endpoint_base_url: json_string(input, "endpoint_base_url")?,
            model: json_string(input, "model")?,
            realtime_model: json_string(input, "realtime_model").unwrap_or_default(),
            backend: json_string(input, "backend")?,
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
            prompt: json_string(input, "prompt").unwrap_or_default(),
            developer_mode: json_bool(input, "developer_mode").unwrap_or(false),
            detected_capability: json_string(input, "detected_capability")
                .unwrap_or_else(|| "unknown".to_owned()),
            capability_endpoint: json_string(input, "capability_endpoint").unwrap_or_default(),
            capability_model: json_string(input, "capability_model").unwrap_or_default(),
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
            realtime_model: settings.realtime_model.clone(),
            backend: match settings.backend {
                RecognitionBackendSelection::OpenAiCompatible => "openai-compatible",
                RecognitionBackendSelection::LocalFuture => "local-future",
            }
            .to_owned(),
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
            detected_capability: settings.detected_capability.as_str().to_owned(),
            capability_endpoint: settings.capability_endpoint.clone(),
            capability_model: settings.capability_model.clone(),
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

fn parse_backend(value: &str) -> RecognitionBackendSelection {
    match value {
        "local-future" => RecognitionBackendSelection::LocalFuture,
        _ => RecognitionBackendSelection::OpenAiCompatible,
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
        assert_eq!(settings.realtime_model, "");
        assert_eq!(settings.resolved_realtime_model(), DEFAULT_MODEL);
        assert!(settings.partial_transcripts);
        assert_eq!(settings.output_mode, OutputMode::AutoInsert);
    }

    #[test]
    fn settings_persist_without_api_key_plaintext() {
        let temp =
            std::env::temp_dir().join(format!("nyvox-settings-test-{}.json", std::process::id()));
        let store = PersistentSettingsStore::new(&temp);
        let settings = VoiceInputSettings {
            activation_mode: ActivationMode::Toggle,
            realtime_model: "gpt-realtime-whisper".to_owned(),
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
        assert_eq!(loaded.realtime_model, "gpt-realtime-whisper");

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
    fn detected_capability_string_roundtrip() {
        for cap in [
            DetectedCapability::Unknown,
            DetectedCapability::BatchOnly,
            DetectedCapability::BatchSse,
            DetectedCapability::Realtime,
        ] {
            assert_eq!(DetectedCapability::from_str_lenient(cap.as_str()), cap);
        }
        assert_eq!(
            DetectedCapability::from_str_lenient("bogus"),
            DetectedCapability::Unknown
        );
        assert!(DetectedCapability::Realtime.prefers_realtime());
        assert!(!DetectedCapability::BatchSse.prefers_realtime());
    }

    #[test]
    fn fresh_capability_is_stale_when_config_changes() {
        let mut settings = VoiceInputSettings {
            detected_capability: DetectedCapability::Realtime,
            ..VoiceInputSettings::default()
        };
        settings.capability_endpoint = settings.endpoint_base_url.clone();
        settings.capability_model = settings.capability_model_key();
        // Measured against the current endpoint/model → fresh.
        assert_eq!(settings.fresh_capability(), DetectedCapability::Realtime);
        // Changing the model invalidates the persisted verdict.
        settings.model = "different-model".to_owned();
        assert_eq!(settings.fresh_capability(), DetectedCapability::Unknown);
    }

    #[test]
    fn new_fields_persist_and_reload() {
        let temp =
            std::env::temp_dir().join(format!("nyvox-settings-caps-{}.json", std::process::id()));
        let store = PersistentSettingsStore::new(&temp);
        let settings = VoiceInputSettings {
            prompt: "繁體中文".to_owned(),
            realtime_model: "gpt-realtime-whisper".to_owned(),
            developer_mode: true,
            detected_capability: DetectedCapability::Realtime,
            capability_endpoint: "https://api.openai.com/v1".to_owned(),
            capability_model: "gpt-4o-mini-transcribe|gpt-realtime-whisper".to_owned(),
            ..VoiceInputSettings::default()
        };

        store.save(&settings).unwrap();
        let loaded = store.load().unwrap().settings;

        assert_eq!(loaded.prompt, "繁體中文");
        assert_eq!(loaded.realtime_model, "gpt-realtime-whisper");
        assert!(loaded.developer_mode);
        assert_eq!(loaded.detected_capability, DetectedCapability::Realtime);
        assert_eq!(loaded.capability_endpoint, "https://api.openai.com/v1");
        assert_eq!(
            loaded.capability_model,
            "gpt-4o-mini-transcribe|gpt-realtime-whisper"
        );

        let _ = fs::remove_file(temp);
    }

    #[test]
    fn older_settings_without_realtime_model_load_empty_default() {
        let json = r#"{
  "activation_mode": "push-to-talk",
  "hotkey": "CmdOrCtrl+Shift+Space",
  "language": "mixed-zh-en",
  "endpoint_base_url": "https://api.openai.com/v1",
  "model": "gpt-4o-mini-transcribe",
  "backend": "openai-compatible",
  "partial_transcripts": true,
  "output_mode": "auto-insert",
  "onboarding_complete": true,
  "onboarding_dismissed": false,
  "remote_disclosure_acknowledged": true,
  "min_recording_ms": 300,
  "max_recording_ms": 60000,
  "pre_roll_ms": 200,
  "post_roll_ms": 300
}"#;

        let loaded = SettingsFile::from_json(json).unwrap().into_settings();

        assert_eq!(loaded.realtime_model, "");
        assert_eq!(loaded.resolved_realtime_model(), "gpt-4o-mini-transcribe");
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
