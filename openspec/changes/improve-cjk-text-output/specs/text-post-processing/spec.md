## ADDED Requirements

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

## MODIFIED Requirements

### Requirement: Mixed Chinese and English formatting
The system SHALL format mixed Chinese and English transcripts with readable spacing and punctuation, applying only faithful formatting that changes spacing, punctuation form, and known-term casing — never the user's wording. Auto spacing SHALL insert a single space at boundaries between CJK characters and adjacent half-width content (letters, digits, and symbols such as %, °, $), while keeping a symbol attached to its number. Punctuation width SHALL be user-selectable as leave-unchanged or convert-to-full-width. Optional word-casing correction SHALL be available and off by default. Auto spacing SHALL default on for Chinese locales and off for non-Chinese locales; punctuation width and word correction SHALL default off for all locales. Each SHALL be user-overridable.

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

#### Scenario: Word correction off by default
- **WHEN** word-casing correction is off
- **THEN** the post processor leaves all words exactly as recognized

#### Scenario: Word correction on
- **WHEN** word-casing correction is on
- **THEN** the post processor normalizes only known-term casing (for example github to GitHub) and leaves other words unchanged

#### Scenario: Non-Chinese locale defaults off
- **WHEN** the active locale is not Chinese (for example Japanese, Korean, English) and the user has not opted in
- **THEN** the Chinese-oriented spacing and punctuation-width features are off so non-Chinese text is not reformatted

## REMOVED Requirements

### Requirement: Traditional Chinese output profile
**Reason**: Superseded by "Faithful output script normalization". The always-on, table-based Simplified→Traditional behavior is replaced by a faithful, user-selectable (Off / Traditional / Simplified) character-form conversion that disambiguates one-to-many mappings and never substitutes regional vocabulary.
**Migration**: The default for zh-TW locales remains effectively Traditional, so existing Taiwan users see equivalent or better Traditional output with no manual action.
