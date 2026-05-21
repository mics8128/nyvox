## MODIFIED Requirements

### Requirement: Mixed Chinese and English formatting
The system SHALL format mixed Chinese and English transcripts with readable spacing and punctuation, applying only faithful formatting that changes spacing, punctuation form, and known-term casing — never the user's wording. Auto spacing SHALL insert a single space at boundaries between CJK characters and adjacent half-width content (letters, digits, and symbols such as %, °, $), while keeping a symbol attached to its number. Punctuation width SHALL be user-selectable as leave-unchanged or convert-to-full-width. Optional word-casing correction SHALL be available and off by default. These Chinese-oriented formatting features SHALL default on for Chinese locales and off for non-Chinese locales, and each SHALL be user-overridable.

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
