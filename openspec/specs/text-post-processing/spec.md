# text-post-processing Specification

## Purpose
Defines final transcript cleanup and Traditional Chinese output shaping before insertion.
## Requirements
### Requirement: Final transcript normalization
The system SHALL normalize recognized text into user-insertable final text before system insertion.

#### Scenario: Basic cleanup
- **WHEN** recognition returns leading spaces, trailing spaces, or repeated whitespace
- **THEN** the post processor returns text with normalized whitespace

#### Scenario: Empty transcript
- **WHEN** recognition returns no meaningful text after cleanup
- **THEN** the post processor returns an empty result and prevents text insertion

### Requirement: Mixed Chinese and English formatting
The system SHALL format mixed Chinese and English transcripts with readable spacing and punctuation, applying only faithful formatting that changes spacing and punctuation form — never the user's wording. Auto spacing SHALL insert a single space at boundaries between CJK characters and adjacent half-width content (letters, digits, and symbols such as %), while keeping a symbol attached to its number, and SHALL not space code-prefix patterns such as %s or $1. Punctuation width SHALL be user-selectable as leave-unchanged or convert-to-full-width, converting only in CJK context. Auto spacing SHALL default on for Chinese locales and off for non-Chinese locales; punctuation width SHALL default off for all locales. Each SHALL be user-overridable.

#### Scenario: English term inside Chinese sentence
- **WHEN** recognition returns an English word or acronym inside a Chinese sentence and auto spacing is enabled
- **THEN** the post processor preserves the English term unchanged and inserts readable spaces at the CJK↔Latin boundaries

#### Scenario: CJK and half-width symbol spacing
- **WHEN** auto spacing is enabled and recognized text places a half-width symbol attached to a number directly against a CJK character (for example 82%用到)
- **THEN** the post processor inserts one space at the CJK↔half-width boundary (82% 用到) while keeping the symbol attached to its number (82%)

#### Scenario: Spoken punctuation
- **WHEN** recognition returns spoken punctuation tokens such as comma, period, question mark, or newline commands
- **THEN** the post processor converts supported tokens into the configured punctuation characters

#### Scenario: Punctuation width left unchanged
- **WHEN** punctuation width is set to leave-unchanged
- **THEN** the post processor does not convert punctuation between half-width and full-width forms

#### Scenario: Punctuation width converted to full-width
- **WHEN** punctuation width is set to full-width
- **THEN** the post processor converts half-width punctuation in Chinese text to its full-width form (for example , . ? to ，。？) without altering wording

#### Scenario: Non-Chinese locale defaults off
- **WHEN** the active locale is not Chinese (for example Japanese, Korean, English) and the user has not opted in
- **THEN** the Chinese-oriented spacing and punctuation-width features are off so non-Chinese text is not reformatted

### Requirement: User vocabulary hook
The system SHALL provide a vocabulary hook for preferred terms, names, and domain phrases.

#### Scenario: Preferred term configured
- **WHEN** recognition returns a phrase matching a configured vocabulary alias
- **THEN** the post processor replaces it with the preferred term

#### Scenario: No vocabulary match
- **WHEN** recognition text has no configured vocabulary match
- **THEN** the post processor leaves the text unchanged except for other enabled normalization rules

### Requirement: Partial transcript stability
The system SHALL apply post-processing to streaming partial transcripts so that visible deltas remain monotonic and do not flicker between formats during a single session.

#### Scenario: Partial delta arrives
- **WHEN** a streaming partial transcript delta is delivered to post-processing
- **THEN** the post processor produces a display-stable partial result that does not retract previously displayed characters except when the upstream transcript itself revises them

#### Scenario: Final transcript replaces partials
- **WHEN** the streaming completed event delivers the final transcript
- **THEN** the post processor reapplies the full normalization and emits the final text for insertion, replacing any partial display in a single update

### Requirement: Faithful output script normalization
The system SHALL provide an output script normalization step that converts only Han character forms between Simplified and Traditional Chinese, selectable as Off, Traditional, or Simplified. The conversion SHALL be faithful: it SHALL change only the character script form and SHALL NOT substitute regional vocabulary or otherwise alter the user's word choice. It SHALL resolve one-to-many Simplified→Traditional mappings using contextual (phrase-level) disambiguation. It SHALL affect only Han characters, leaving Latin letters, digits, punctuation, whitespace, and non-Han scripts (for example Hangul or Japanese kana) unchanged. When Off, recognized text SHALL pass through with no script conversion.

#### Scenario: Traditional mode preserves the user's wording
- **WHEN** output script is Traditional and recognized text contains a vocabulary variant the user actually spoke (for example 軟件 or 視頻)
- **THEN** the post processor keeps those exact words (軟件 stays 軟件, 視頻 stays 視頻) and does not substitute a regional synonym such as 軟體 or 影片

#### Scenario: Simplified characters normalized to Traditional faithfully
- **WHEN** output script is Traditional and recognized text contains Simplified Han characters (for example 这个 or 软件)
- **THEN** the post processor converts the character forms to Traditional (這個, 軟件) without changing the word

#### Scenario: One-to-many disambiguation
- **WHEN** output script is Traditional and the text contains an ambiguous Simplified character whose Traditional form depends on context (for example 头发 versus 发现)
- **THEN** the post processor selects the contextually correct Traditional form (頭髮; 發現)

#### Scenario: Simplified direction
- **WHEN** output script is Simplified and recognized text contains Traditional Han characters (for example 這個)
- **THEN** the post processor converts the character forms to Simplified (这个) without substituting vocabulary

#### Scenario: Off passes text through
- **WHEN** output script is Off
- **THEN** recognized text is returned with no script conversion

#### Scenario: Non-Han text untouched by script normalization
- **WHEN** recognized text contains English words, numbers, punctuation, or non-Chinese scripts (for example Japanese kana or Hangul)
- **THEN** the post processor leaves them unchanged regardless of the selected output script

#### Scenario: Conversion applies to the final transcript
- **WHEN** script normalization is enabled
- **THEN** it applies deterministically to the final inserted transcript; the live partial preview is shown as recognized and is replaced by the converted final in a single update

### Requirement: CJK-first post-processing boundary
The system SHALL position Nyvox as CJK-first while keeping language-specific post-processing faithful and reviewable. Chinese built-in processing MAY include faithful script conversion and Chinese typography normalization. Japanese and Korean SHALL be first-class UI and recognition locales, but SHALL pass through language-specific post-processing by default unless future native-reviewed rules are explicitly added.

#### Scenario: Korean text passes through by default
- **WHEN** the active locale is Korean and the user has not enabled Chinese-specific output formatting
- **THEN** the post processor does not apply Chinese script conversion, Chinese auto-spacing, Chinese punctuation-width conversion, Korean spacing correction, Hangul/Hanja conversion, or Korean wording rewrites

#### Scenario: Japanese text passes through by default
- **WHEN** the active locale is Japanese and the user has not enabled Chinese-specific output formatting
- **THEN** the post processor does not apply Chinese script conversion, Chinese auto-spacing, Japanese script conversion, or Japanese wording rewrites

#### Scenario: Chinese processing remains available
- **WHEN** the active locale or output settings enable Chinese script/typography processing
- **THEN** the system applies only the faithful Chinese transformations defined by the Chinese text-processing requirements and does not infer Japanese or Korean rewrite rules from them

#### Scenario: Future JK rule requires native review
- **WHEN** a future change proposes Japanese or Korean language-specific post-processing such as spacing correction, Hanja conversion, grammar correction, honorific handling, or style rewriting
- **THEN** the change must include native-speaker or domain-reviewed examples and tests before the rule can become a default behavior

### Requirement: Korean recognition prompt boundary
The system SHALL allow users to write recognition prompts for Korean or mixed CJK dictation, but SHALL NOT seed Korean-specific rewriting instructions by default in this change.

#### Scenario: User-provided Korean prompt
- **WHEN** the user enters a Korean recognition prompt
- **THEN** the recognition engine sends it through the existing prompt mechanism on prompt-compatible paths

#### Scenario: No default Korean rewrite prompt
- **WHEN** the UI locale is Korean and the user has not edited the recognition prompt
- **THEN** the system does not add hidden Korean grammar, spacing, honorific, or style instructions beyond the existing saved recognition prompt behavior

