## ADDED Requirements

### Requirement: Output text formatting controls in settings
The settings shell SHALL expose, in the Output section, a grouped set of Chinese text formatting controls — Auto spacing (on / off), Punctuation width (leave-unchanged / full-width), and Word correction (on / off) — each shown with a short description of its effect, and SHALL apply and persist the selections. Initial values SHALL be derived from the active UI locale: Auto spacing on for zh-TW and zh-CN and off otherwise; Punctuation width leave-unchanged for all locales; Word correction off for all locales.

#### Scenario: Adjust a formatting control
- **WHEN** the user opens Output settings and changes Auto spacing, Punctuation width, or Word correction
- **THEN** the choice is persisted, applied to subsequent voice sessions, and retained on the next launch

#### Scenario: Controls carry descriptions
- **WHEN** the user opens the formatting controls
- **THEN** each control lists its options with a one-line description of what it does

#### Scenario: Locale-derived defaults
- **WHEN** the formatting controls have no saved values
- **THEN** Auto spacing defaults on for Chinese locales and off otherwise, Punctuation width defaults to leave-unchanged, and Word correction defaults off
