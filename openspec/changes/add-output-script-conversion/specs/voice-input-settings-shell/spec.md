## ADDED Requirements

### Requirement: Output script selection in settings
The settings shell SHALL expose an Output script control in the Output section with three options — Off, Traditional, and Simplified — each shown with a short description of its effect, and SHALL apply and persist the selection. The control's initial value SHALL be derived from the active UI locale (Traditional for zh-TW, Simplified for zh-CN, Off otherwise) until the user changes it.

#### Scenario: Choose output script
- **WHEN** the user opens Output settings and selects an output script option
- **THEN** the choice is persisted, applied to subsequent voice sessions, and retained on the next launch

#### Scenario: Options carry descriptions
- **WHEN** the user opens the Output script control
- **THEN** it lists Off, Traditional, and Simplified, each with a one-line description of what it does (for example, Traditional: convert Simplified characters to Traditional without changing your wording)

#### Scenario: Locale-derived default
- **WHEN** the Output script control has no saved value
- **THEN** it defaults from the active locale (zh-TW → Traditional, zh-CN → Simplified, otherwise Off)
