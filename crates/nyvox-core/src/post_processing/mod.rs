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

impl PostProcessedText {
    fn new(text: String) -> Self {
        let is_empty = text.trim().is_empty();
        Self { text, is_empty }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VocabularyEntry {
    pub alias: String,
    pub preferred: String,
}

impl VocabularyEntry {
    pub fn new(alias: impl Into<String>, preferred: impl Into<String>) -> Self {
        Self {
            alias: alias.into(),
            preferred: preferred.into(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BasicTextPostProcessor {
    vocabulary: Vec<VocabularyEntry>,
}

impl BasicTextPostProcessor {
    pub fn new(vocabulary: Vec<VocabularyEntry>) -> Self {
        Self { vocabulary }
    }

    fn process(&self, input: &str, profile: TextProfile, partial: bool) -> PostProcessedText {
        let mut text = normalize_whitespace(input, partial);

        if profile.vocabulary {
            text = apply_vocabulary(&text, &self.vocabulary);
        }

        if profile.spoken_punctuation {
            text = apply_spoken_punctuation(&text);
        }

        if matches!(
            profile.language,
            LanguagePreference::TraditionalChinese
                | LanguagePreference::MixedTraditionalChineseEnglish
        ) {
            text = simplified_to_traditional(&text);
        }

        text = format_mixed_chinese_english(&text);
        text = cleanup_punctuation_spacing(&text);
        if !partial {
            text = text.trim().to_owned();
        }

        PostProcessedText::new(text)
    }
}

impl TextPostProcessor for BasicTextPostProcessor {
    fn process_final(&self, input: &str, profile: TextProfile) -> PostProcessedText {
        self.process(input, profile, false)
    }

    fn process_partial(&self, input: &str, profile: TextProfile) -> PostProcessedText {
        self.process(input, profile, true)
    }
}

fn normalize_whitespace(input: &str, partial: bool) -> String {
    let joined = input.split_whitespace().collect::<Vec<_>>().join(" ");
    if partial && input.ends_with(char::is_whitespace) && !joined.is_empty() {
        format!("{joined} ")
    } else {
        joined
    }
}

fn apply_vocabulary(input: &str, vocabulary: &[VocabularyEntry]) -> String {
    vocabulary.iter().fold(input.to_owned(), |text, entry| {
        if entry.alias.is_empty() {
            text
        } else {
            text.replace(&entry.alias, &entry.preferred)
        }
    })
}

fn apply_spoken_punctuation(input: &str) -> String {
    let mut text = input.to_owned();
    for (spoken, punctuation) in [
        ("question mark", "?"),
        ("new line", "\n"),
        ("newline", "\n"),
        ("comma", ","),
        ("period", "."),
        ("逗號", "，"),
        ("句號", "。"),
        ("問號", "？"),
        ("换行", "\n"),
        ("換行", "\n"),
    ] {
        text = replace_token_or_phrase(&text, spoken, punctuation);
    }
    text
}

fn replace_token_or_phrase(input: &str, spoken: &str, punctuation: &str) -> String {
    if spoken.chars().any(is_cjk) {
        return input.replace(spoken, punctuation);
    }

    let mut output = String::new();
    let mut rest = input;
    while let Some(index) = rest.to_ascii_lowercase().find(spoken) {
        let (before, after_with_token) = rest.split_at(index);
        output.push_str(before);
        let after = &after_with_token[spoken.len()..];
        let left_ok = before
            .chars()
            .next_back()
            .is_none_or(|character| !character.is_ascii_alphanumeric());
        let right_ok = after
            .chars()
            .next()
            .is_none_or(|character| !character.is_ascii_alphanumeric());
        if left_ok && right_ok {
            output.push_str(punctuation);
        } else {
            output.push_str(&after_with_token[..spoken.len()]);
        }
        rest = after;
    }
    output.push_str(rest);
    output
}

fn simplified_to_traditional(input: &str) -> String {
    input
        .chars()
        .map(|character| match character {
            '汉' => '漢',
            '语' => '語',
            '体' => '體',
            '简' => '簡',
            '发' => '發',
            '现' => '現',
            '这' => '這',
            '个' => '個',
            '里' => '裡',
            '后' => '後',
            '台' => '臺',
            '湾' => '灣',
            '换' => '換',
            '号' => '號',
            '问' => '問',
            _ => character,
        })
        .collect()
}

fn format_mixed_chinese_english(input: &str) -> String {
    let mut output = String::new();
    let mut previous: Option<char> = None;

    for character in input.chars() {
        if let Some(previous_character) = previous {
            if needs_space_between(previous_character, character) && !output.ends_with(' ') {
                output.push(' ');
            }
        }
        output.push(character);
        previous = Some(character);
    }

    output
}

fn needs_space_between(left: char, right: char) -> bool {
    (is_cjk(left) && is_ascii_word(right)) || (is_ascii_word(left) && is_cjk(right))
}

fn cleanup_punctuation_spacing(input: &str) -> String {
    let mut text = input.to_owned();
    for punctuation in [",", ".", "?", "，", "。", "？", "！", "；", "："] {
        text = text.replace(&format!(" {punctuation}"), punctuation);
    }
    text = text.replace("\n ", "\n").replace(" \n", "\n");
    normalize_whitespace_preserving_newlines(&text)
}

fn normalize_whitespace_preserving_newlines(input: &str) -> String {
    input
        .split('\n')
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n")
}

fn is_ascii_word(character: char) -> bool {
    character.is_ascii_alphanumeric()
}

fn is_cjk(character: char) -> bool {
    matches!(
        character as u32,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn processor() -> BasicTextPostProcessor {
        BasicTextPostProcessor::new(vec![VocabularyEntry::new("open ai", "OpenAI")])
    }

    #[test]
    fn final_cleanup_trims_and_deduplicates_whitespace() {
        let result = processor().process_final("  hello   nyvox  ", TextProfile::default());

        assert_eq!(result.text, "hello nyvox");
        assert!(!result.is_empty);
    }

    #[test]
    fn empty_transcript_is_marked_empty() {
        let result = processor().process_final(" \n\t ", TextProfile::default());

        assert_eq!(result.text, "");
        assert!(result.is_empty);
    }

    #[test]
    fn simplified_chinese_converts_to_traditional_by_default() {
        let result = processor().process_final("简体中文和台湾", TextProfile::default());

        assert_eq!(result.text, "簡體中文和臺灣");
    }

    #[test]
    fn mixed_chinese_english_spacing_is_readable() {
        let result = processor().process_final("我想用Nyvox輸入OpenAI文字", TextProfile::default());

        assert_eq!(result.text, "我想用 Nyvox 輸入 OpenAI 文字");
    }

    #[test]
    fn spoken_punctuation_maps_basic_commands() {
        let result = processor().process_final(
            "hello comma world period new line ok question mark",
            TextProfile::default(),
        );

        assert_eq!(result.text, "hello, world.\nok?");
    }

    #[test]
    fn chinese_spoken_punctuation_maps_basic_commands() {
        let result =
            processor().process_final("你好逗號世界句號換行可以嗎問號", TextProfile::default());

        assert_eq!(result.text, "你好，世界。\n可以嗎？");
    }

    #[test]
    fn vocabulary_replaces_preferred_terms() {
        let result = processor().process_final("我在使用 open ai API", TextProfile::default());

        assert_eq!(result.text, "我在使用 OpenAI API");
    }

    #[test]
    fn partial_processing_is_stable_and_monotonic_for_display() {
        let result = processor().process_partial("我想用Nyvox  ", TextProfile::default());

        assert_eq!(result.text, "我想用 Nyvox");
        assert!(!result.is_empty);
    }
}
