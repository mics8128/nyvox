use std::sync::OnceLock;

use ferrous_opencc::config::BuiltinConfig;
use ferrous_opencc::OpenCC;
use regex::Regex;

use crate::types::LanguagePreference;

pub trait TextPostProcessor {
    fn process_final(&self, input: &str, profile: TextProfile) -> PostProcessedText;
    fn process_partial(&self, input: &str, profile: TextProfile) -> PostProcessedText;
}

/// Output script normalization direction. Faithful character-form conversion
/// only (OpenCC `s2t` / `t2s`), never regional vocabulary substitution.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum OutputScript {
    Off,
    #[default]
    Traditional,
    Simplified,
}

/// Punctuation width normalization. `FullWidth` converts half-width punctuation
/// to full-width, but only in CJK context (ports AutoCorrect's `fullwidth`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PunctuationWidth {
    #[default]
    Off,
    FullWidth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextProfile {
    pub language: LanguagePreference,
    pub spoken_punctuation: bool,
    pub vocabulary: bool,
    /// Faithful 繁/簡 character-form conversion direction.
    pub output_script: OutputScript,
    /// Insert spaces between CJK and adjacent half-width content.
    pub auto_spacing: bool,
    /// Punctuation width normalization.
    pub punctuation_width: PunctuationWidth,
}

impl Default for TextProfile {
    fn default() -> Self {
        Self {
            language: LanguagePreference::MixedTraditionalChineseEnglish,
            spoken_punctuation: true,
            vocabulary: true,
            output_script: OutputScript::Traditional,
            auto_spacing: true,
            punctuation_width: PunctuationWidth::Off,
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

        // Faithful script normalization (character form only, no vocabulary
        // substitution). Only touches Han characters.
        text = convert_script(&text, profile.output_script);

        if profile.auto_spacing {
            text = apply_cjk_spacing(&text);
        }

        if profile.punctuation_width == PunctuationWidth::FullWidth {
            text = to_fullwidth_in_cjk_context(&text);
        }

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

/// Faithful 繁/簡 conversion via OpenCC `s2t` / `t2s` (character form +
/// contextual disambiguation, e.g. 头发→頭髮 vs 发现→發現). Deliberately NOT
/// `s2twp` / `tw2sp`, which would substitute regional vocabulary (軟件→軟體).
/// Converters are built once per direction and reused.
fn convert_script(text: &str, output_script: OutputScript) -> String {
    let (converter, traditional) = match output_script {
        OutputScript::Off => return text.to_owned(),
        OutputScript::Traditional => (opencc(BuiltinConfig::S2t, &S2T), true),
        OutputScript::Simplified => (opencc(BuiltinConfig::T2s, &T2S), false),
    };
    // If the bundled converter ever fails to load, pass text through unchanged
    // rather than panicking.
    let converted = match converter {
        Some(cc) => cc.convert(text),
        None => return text.to_owned(),
    };
    if traditional {
        fix_s2t_overconversions(&converted)
    } else {
        converted
    }
}

/// Correct known OpenCC s2t over-disambiguations that hurt faithfulness.
/// 了/瞭: OpenCC maps 了解→瞭解, but 了 is usually the perfective particle
/// (e.g. 提供了…), so a stray 瞭解 garbles 提供了解決方案 into 提供瞭解決方案.
/// Default back to 了 — Taiwan accepts 了解, and genuine 明瞭 / 一目瞭然 are
/// untouched because they are not the 瞭解 sequence.
fn fix_s2t_overconversions(text: &str) -> String {
    if text.contains('瞭') {
        text.replace("瞭解", "了解")
    } else {
        text.to_owned()
    }
}

static S2T: OnceLock<Option<OpenCC>> = OnceLock::new();
static T2S: OnceLock<Option<OpenCC>> = OnceLock::new();

fn opencc(
    config: BuiltinConfig,
    cell: &'static OnceLock<Option<OpenCC>>,
) -> Option<&'static OpenCC> {
    cell.get_or_init(|| OpenCC::from_config(config).ok())
        .as_ref()
}

/// CJK↔half-width spacing. Spacing rules ported from AutoCorrect (MIT,
/// © 2020 Jason Lee, https://github.com/huacnlee/autocorrect, src/rule):
/// space between Han and ASCII letters/digits, and between a number-percent and
/// Han, while keeping a symbol attached to its number and not spacing
/// code-prefix patterns like `%s` / `$1`.
fn apply_cjk_spacing(text: &str) -> String {
    let mut out = text.to_owned();
    for (re, replacement) in spacing_rules() {
        out = re.replace_all(&out, *replacement).into_owned();
    }
    out
}

fn spacing_rules() -> &'static [(Regex, &'static str)] {
    static RULES: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    RULES.get_or_init(|| {
        vec![
            // Han before ASCII letter/digit
            (Regex::new(r"(\p{Han})([0-9A-Za-z])").unwrap(), "$1 $2"),
            // ASCII letter/digit before Han
            (Regex::new(r"([0-9A-Za-z])(\p{Han})").unwrap(), "$1 $2"),
            // Number-percent before Han (e.g. 82%中文 -> 82% 中文)
            (Regex::new(r"([0-9]%)(\p{Han})").unwrap(), "$1 $2"),
            // Letter/number with +/# suffix before Han (C++中文, 300+中文, C#中文)
            (Regex::new(r"([0-9A-Za-z][+#]+)(\p{Han})").unwrap(), "$1 $2"),
            // Han before a signed number (中文+100, 中文-5)
            (Regex::new(r"(\p{Han})([+\-][0-9])").unwrap(), "$1 $2"),
            // Brackets adjacent to Han (你好(世界) -> 你好 (世界))
            (Regex::new(r"(\p{Han})([\[(])").unwrap(), "$1 $2"),
            (Regex::new(r"([\])])(\p{Han})").unwrap(), "$1 $2"),
        ]
    })
}

/// Convert half-width punctuation to full-width, but only in CJK context (ports
/// AutoCorrect's `fullwidth` rule). `;` is deliberately not converted; decimals
/// (3.14), URLs (Backbone.js), and code stay untouched because they have no CJK
/// neighbor.
fn to_fullwidth_in_cjk_context(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let count = chars.len();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < count {
        let character = chars[index];
        if let Some(full) = fullwidth_of(character) {
            let left_cjk =
                nearest_non_space(&chars[..index].iter().rev().copied().collect::<Vec<_>>())
                    .is_some_and(is_cjk);
            let right_cjk = nearest_non_space(&chars[index + 1..]).is_some_and(is_cjk);
            if left_cjk || right_cjk {
                if left_cjk {
                    while out.ends_with(' ') {
                        out.pop();
                    }
                }
                out.push(full);
                index += 1;
                if right_cjk {
                    while index < count && chars[index] == ' ' {
                        index += 1;
                    }
                }
                continue;
            }
        }
        out.push(character);
        index += 1;
    }
    out
}

fn fullwidth_of(character: char) -> Option<char> {
    match character {
        ',' => Some('，'),
        '.' => Some('。'),
        ':' => Some('：'),
        '!' => Some('！'),
        '?' => Some('？'),
        _ => None,
    }
}

fn nearest_non_space(chars: &[char]) -> Option<char> {
    chars.iter().copied().find(|c| *c != ' ')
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

fn is_cjk(character: char) -> bool {
    matches!(
        character as u32,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2FA1F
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
    fn traditional_mode_keeps_user_wording_no_vocab_substitution() {
        // Faithful: 軟件 / 視頻 must NOT become 軟體 / 影片 in Traditional mode.
        let result = processor().process_final("軟件和視頻", TextProfile::default());

        assert_eq!(result.text, "軟件和視頻");
    }

    #[test]
    fn simplified_leak_normalized_to_traditional_faithfully() {
        let result = processor().process_final("这个软件", TextProfile::default());

        assert_eq!(result.text, "這個軟件");
    }

    #[test]
    fn one_to_many_disambiguation() {
        let head = processor().process_final("头发", TextProfile::default());
        let find = processor().process_final("发现", TextProfile::default());

        assert_eq!(head.text, "頭髮");
        assert_eq!(find.text, "發現");
    }

    #[test]
    fn korean_text_passes_through_unchanged_by_default() {
        // Korean-locale defaults are pass-through: no Chinese script conversion,
        // auto-spacing, or punctuation-width changes.
        let profile = TextProfile {
            output_script: OutputScript::Off,
            auto_spacing: false,
            punctuation_width: PunctuationWidth::Off,
            ..TextProfile::default()
        };
        let result = processor().process_final("안녕하세요 테스트입니다", profile);

        assert_eq!(result.text, "안녕하세요 테스트입니다");
    }

    #[test]
    fn korean_hangul_is_not_chinese_script_converted_or_spaced() {
        // Even with Chinese formatting fully ON, Hangul is not Han: it is never
        // script-converted, Hanja-converted, or subjected to CJK↔Latin spacing.
        let profile = TextProfile {
            output_script: OutputScript::Traditional,
            auto_spacing: true,
            punctuation_width: PunctuationWidth::FullWidth,
            ..TextProfile::default()
        };
        let result = processor().process_final("한국어test123", profile);

        assert_eq!(result.text, "한국어test123");
    }

    #[test]
    fn simplified_direction_no_vocabulary_substitution() {
        let profile = TextProfile {
            output_script: OutputScript::Simplified,
            ..TextProfile::default()
        };
        let result = processor().process_final("這個軟體", profile);

        assert_eq!(result.text, "这个软体");
    }

    #[test]
    fn output_script_off_passes_through() {
        let profile = TextProfile {
            output_script: OutputScript::Off,
            auto_spacing: false,
            ..TextProfile::default()
        };
        let result = processor().process_final("这个软件", profile);

        assert_eq!(result.text, "这个软件");
    }

    #[test]
    fn percent_symbol_gets_space_before_cjk() {
        let profile = TextProfile {
            output_script: OutputScript::Off,
            ..TextProfile::default()
        };
        let result = processor().process_final("82%用到27號", profile);

        assert_eq!(result.text, "82% 用到 27 號");
    }

    #[test]
    fn combined_conversion_and_spacing() {
        let result = processor().process_final("这个用了82%", TextProfile::default());

        assert_eq!(result.text, "這個用了 82%");
    }

    #[test]
    fn mixed_chinese_english_spacing_is_readable() {
        let result = processor().process_final("我想用Nyvox輸入OpenAI文字", TextProfile::default());

        assert_eq!(result.text, "我想用 Nyvox 輸入 OpenAI 文字");
    }

    #[test]
    fn spoken_punctuation_maps_basic_commands() {
        let profile = TextProfile {
            output_script: OutputScript::Off,
            auto_spacing: false,
            ..TextProfile::default()
        };
        let result = processor().process_final(
            "hello comma world period new line ok question mark",
            profile,
        );

        assert_eq!(result.text, "hello, world.\nok?");
    }

    #[test]
    fn chinese_spoken_punctuation_maps_basic_commands() {
        let profile = TextProfile {
            output_script: OutputScript::Off,
            ..TextProfile::default()
        };
        let result = processor().process_final("你好逗號世界句號換行可以嗎問號", profile);

        assert_eq!(result.text, "你好，世界。\n可以嗎？");
    }

    #[test]
    fn punctuation_width_full_only_in_cjk_context() {
        let profile = TextProfile {
            output_script: OutputScript::Off,
            auto_spacing: false,
            spoken_punctuation: false,
            punctuation_width: PunctuationWidth::FullWidth,
            ..TextProfile::default()
        };
        // Converts in CJK context; leaves decimals and dotted identifiers alone.
        assert_eq!(
            processor().process_final("你好,世界.", profile).text,
            "你好，世界。"
        );
        assert_eq!(
            processor()
                .process_final("版本 3.14 與 Backbone.js", profile)
                .text,
            "版本 3.14 與 Backbone.js"
        );
    }

    #[test]
    fn punctuation_width_off_leaves_punctuation() {
        let profile = TextProfile {
            output_script: OutputScript::Off,
            auto_spacing: false,
            spoken_punctuation: false,
            ..TextProfile::default()
        };
        assert_eq!(
            processor().process_final("你好,世界", profile).text,
            "你好,世界"
        );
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

    #[test]
    fn symbol_suffixed_tokens_space_before_cjk() {
        let profile = TextProfile {
            output_script: OutputScript::Off,
            ..TextProfile::default()
        };
        assert_eq!(
            processor().process_final("C++中文", profile).text,
            "C++ 中文"
        );
        assert_eq!(
            processor().process_final("300+中文", profile).text,
            "300+ 中文"
        );
    }

    #[test]
    fn brackets_get_space_near_cjk() {
        let profile = TextProfile {
            output_script: OutputScript::Off,
            ..TextProfile::default()
        };
        assert_eq!(
            processor().process_final("你好(世界)", profile).text,
            "你好 (世界)"
        );
    }

    #[test]
    fn fullwidth_does_not_promote_time_colon() {
        let profile = TextProfile {
            output_script: OutputScript::Off,
            auto_spacing: false,
            spoken_punctuation: false,
            punctuation_width: PunctuationWidth::FullWidth,
            ..TextProfile::default()
        };
        assert_eq!(
            processor().process_final("会议12:30开始", profile).text,
            "会议12:30开始"
        );
    }

    #[test]
    fn s2t_does_not_mangle_le_particle_into_liao() {
        // OpenCC maps 了解→瞭解; the 了 particle in 提供了解决方案 must stay 了.
        let result = processor().process_final("我提供了解决方案", TextProfile::default());
        assert_eq!(result.text, "我提供了解決方案");
    }

    #[test]
    fn off_leaves_japanese_kanji_untouched() {
        // Japanese shinjitai must not be Chinese-converted when output script is Off.
        let profile = TextProfile {
            output_script: OutputScript::Off,
            auto_spacing: false,
            ..TextProfile::default()
        };
        assert_eq!(
            processor().process_final("広島と東京", profile).text,
            "広島と東京"
        );
    }
}
