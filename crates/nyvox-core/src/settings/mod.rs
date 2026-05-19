use std::time::Duration;

use crate::insertion::OutputMode;
use crate::types::LanguagePreference;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceInputSettings {
    pub activation_mode: ActivationMode,
    pub language: LanguagePreference,
    pub endpoint_base_url: String,
    pub model: String,
    pub partial_transcripts: bool,
    pub output_mode: OutputMode,
    pub onboarding_complete: bool,
    pub remote_disclosure_acknowledged: bool,
    pub max_recording: Duration,
}

impl Default for VoiceInputSettings {
    fn default() -> Self {
        Self {
            activation_mode: ActivationMode::PushToTalk,
            language: LanguagePreference::MixedTraditionalChineseEnglish,
            endpoint_base_url: "https://api.openai.com".to_owned(),
            model: "gpt-4o-mini-transcribe".to_owned(),
            partial_transcripts: true,
            output_mode: OutputMode::AutoInsert,
            onboarding_complete: false,
            remote_disclosure_acknowledged: false,
            max_recording: Duration::from_secs(60),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActivationMode {
    PushToTalk,
    Toggle,
}
