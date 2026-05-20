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
    pub hotkey_binding: HotkeyBinding,
    pub language: LanguagePreference,
    pub endpoint_base_url: String,
    pub model: String,
    pub backend: RecognitionBackendSelection,
    pub partial_transcripts: bool,
    pub output_mode: OutputMode,
    pub onboarding_complete: bool,
    pub onboarding_dismissed: bool,
    pub remote_disclosure_acknowledged: bool,
    pub capture_limits: CaptureLimitSettings,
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
            endpoint_base_url: DEFAULT_ENDPOINT_BASE_URL.to_owned(),
            model: DEFAULT_MODEL.to_owned(),
            backend: RecognitionBackendSelection::OpenAiCompatible,
            partial_transcripts: true,
            output_mode: OutputMode::AutoInsert,
            onboarding_complete: false,
            onboarding_dismissed: false,
            remote_disclosure_acknowledged: false,
            capture_limits: CaptureLimitSettings::default(),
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
    endpoint_base_url: String,
    model: String,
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
            endpoint_base_url: self.endpoint_base_url,
            model: self.model,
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
                "  \"endpoint_base_url\": \"{}\",\n",
                "  \"model\": \"{}\",\n",
                "  \"backend\": \"{}\",\n",
                "  \"partial_transcripts\": {},\n",
                "  \"output_mode\": \"{}\",\n",
                "  \"onboarding_complete\": {},\n",
                "  \"onboarding_dismissed\": {},\n",
                "  \"remote_disclosure_acknowledged\": {},\n",
                "  \"min_recording_ms\": {},\n",
                "  \"max_recording_ms\": {},\n",
                "  \"pre_roll_ms\": {},\n",
                "  \"post_roll_ms\": {}\n",
                "}}\n"
            ),
            escape_json(&self.activation_mode),
            escape_json(&self.hotkey),
            escape_json(&self.hotkey_binding),
            escape_json(&self.language),
            escape_json(&self.endpoint_base_url),
            escape_json(&self.model),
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
        )
    }

    fn from_json(input: &str) -> Option<Self> {
        Some(Self {
            activation_mode: json_string(input, "activation_mode")?,
            hotkey: json_string(input, "hotkey")?,
            hotkey_binding: json_string(input, "hotkey_binding")
                .or_else(|| json_string(input, "hotkey"))?,
            language: json_string(input, "language")?,
            endpoint_base_url: json_string(input, "endpoint_base_url")?,
            model: json_string(input, "model")?,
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
            endpoint_base_url: settings.endpoint_base_url.clone(),
            model: settings.model.clone(),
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
