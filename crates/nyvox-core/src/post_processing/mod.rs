use crate::types::LanguagePreference;

pub trait TextPostProcessor {
    fn process_final(&self, input: &str, profile: TextProfile) -> PostProcessedText;
    fn process_partial(&self, input: &str, profile: TextProfile) -> PostProcessedText;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextProfile {
    pub language: LanguagePreference,
    pub spoken_punctuation: bool,
    pub vocabulary: bool,
}

impl Default for TextProfile {
    fn default() -> Self {
        Self {
            language: LanguagePreference::MixedTraditionalChineseEnglish,
            spoken_punctuation: true,
            vocabulary: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PostProcessedText {
    pub text: String,
    pub is_empty: bool,
}
