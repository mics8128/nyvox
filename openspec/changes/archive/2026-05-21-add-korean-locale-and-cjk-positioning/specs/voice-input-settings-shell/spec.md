## MODIFIED Requirements

### Requirement: Language selection in settings
The settings shell SHALL expose a Language control that lists the supported locales and applies the selected locale, including Korean (`ko`) as a first-class selectable UI language.

#### Scenario: Choose a language
- **WHEN** the user opens General settings and selects a language from the Language control
- **THEN** the settings UI re-renders in that language, the choice is persisted, and the same language is used on the next launch

#### Scenario: Language control lists supported locales
- **WHEN** the user opens the Language control
- **THEN** it lists exactly the supported locales with their readable names, including Korean (`ko`) displayed as `한국어`, and indicates the active one

#### Scenario: Korean selected
- **WHEN** the user selects Korean from the Language control
- **THEN** settings, onboarding, HUD, diagnostics, and native labels use Korean where localized strings are available, with English fallback only for unexpected missing keys
