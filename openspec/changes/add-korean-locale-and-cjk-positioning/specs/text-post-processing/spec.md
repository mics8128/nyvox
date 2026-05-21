## ADDED Requirements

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
