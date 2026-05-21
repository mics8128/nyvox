## ADDED Requirements

### Requirement: Language selection in settings
The settings shell SHALL expose a Language control that lists the supported locales and applies the selected locale.

#### Scenario: Choose a language
- **WHEN** the user opens General settings and selects a language from the Language control
- **THEN** the settings UI re-renders in that language, the choice is persisted, and the same language is used on the next launch

#### Scenario: Language control lists supported locales
- **WHEN** the user opens the Language control
- **THEN** it lists exactly the supported locales with their readable names and indicates the active one
