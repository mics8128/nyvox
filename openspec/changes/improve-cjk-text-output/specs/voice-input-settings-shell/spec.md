## ADDED Requirements

### Requirement: Output script selection in settings
The settings shell SHALL expose an Output script control in the Output section with three options — Off, Traditional, and Simplified — each shown with a short description of its effect, and SHALL apply and persist the selection. The control's initial value SHALL be derived from the active UI locale (Traditional for zh-TW, Simplified for zh-CN, Off otherwise) until the user changes it.

#### Scenario: Choose output script
- **WHEN** the user opens Output settings and selects an output script option
- **THEN** the choice is persisted, applied to subsequent voice sessions, and retained on the next launch

#### Scenario: Output script options carry descriptions
- **WHEN** the user opens the Output script control
- **THEN** it lists Off, Traditional, and Simplified, each with a one-line description (for example, Traditional: convert Simplified characters to Traditional without changing your wording)

#### Scenario: Output script locale-derived default
- **WHEN** the Output script control has no saved value
- **THEN** it defaults from the resolved active locale (zh-TW → Traditional, zh-CN → Simplified, otherwise Off); a `system` locale is resolved to the OS locale first

### Requirement: Output text formatting controls in settings
The settings shell SHALL expose, in the Output section, a grouped set of Chinese text formatting controls — Auto spacing (on / off), Punctuation width (leave-unchanged / full-width), and Word correction (on / off) — each shown with a short description of its effect, and SHALL apply and persist the selections. Initial values SHALL be derived from the active UI locale: Auto spacing on for zh-TW and zh-CN and off otherwise; Punctuation width leave-unchanged for all locales; Word correction off for all locales.

#### Scenario: Adjust a formatting control
- **WHEN** the user opens Output settings and changes Auto spacing, Punctuation width, or Word correction
- **THEN** the choice is persisted, applied to subsequent voice sessions, and retained on the next launch

#### Scenario: Formatting controls carry descriptions
- **WHEN** the user opens the formatting controls
- **THEN** each control lists its options with a one-line description of what it does

#### Scenario: Formatting locale-derived defaults
- **WHEN** the formatting controls have no saved values
- **THEN** Auto spacing defaults on for Chinese locales and off otherwise (a `system` locale resolved to the OS locale first), Punctuation width defaults to leave-unchanged, and Word correction defaults off
