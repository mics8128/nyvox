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

#### Scenario: Non-Han text untouched
- **WHEN** recognized text contains English words, numbers, punctuation, or non-Chinese scripts (for example Japanese kana or Hangul)
- **THEN** the post processor leaves them unchanged regardless of the selected output script

#### Scenario: Partial and final consistency
- **WHEN** script normalization is enabled
- **THEN** it applies deterministically to both partial and final transcripts so the displayed script does not change mid-session

## REMOVED Requirements

### Requirement: Traditional Chinese output profile
**Reason**: Superseded by "Faithful output script normalization". The always-on, table-based Simplified→Traditional behavior is replaced by a faithful, user-selectable (Off / Traditional / Simplified) character-form conversion that disambiguates one-to-many mappings and never substitutes regional vocabulary.
**Migration**: The default for zh-TW locales remains effectively Traditional, so existing Taiwan users see equivalent or better Traditional output with no manual action.
