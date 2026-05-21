## ADDED Requirements

### Requirement: Record-in-place hotkey setup
The settings shell SHALL present hotkey setup as a record-in-place field with a reduced, contextual control set and visible capture rules, in both settings and onboarding.

#### Scenario: Click field to record
- **WHEN** the user activates the activation-binding field
- **THEN** capture starts in place and the field indicates that it is recording, without requiring a separate dedicated "capture" button

#### Scenario: Live candidate preview in field
- **WHEN** capture is active
- **THEN** the field shows the in-progress chord live and, on completion, shows the captured candidate as pending until it is saved

#### Scenario: Contextual controls
- **WHEN** a captured candidate is pending
- **THEN** the shell offers save and discard for that candidate, and a reset-to-default control remains available, without exposing redundant controls when no candidate is pending

#### Scenario: Capture rules visible
- **WHEN** the user views the hotkey setup
- **THEN** the shell shows the rules for valid activation bindings (such as the modifier and reserved-key constraints) before the user attempts capture

#### Scenario: Onboarding uses the same record-in-place field
- **WHEN** the user reaches the onboarding hotkey step
- **THEN** the same record-in-place field, live preview, and capture rules are presented as in settings

#### Scenario: macOS bare-modifier quick picks
- **WHEN** a macOS user views hotkey setup
- **THEN** the shell offers quick-pick controls for the supported bare right-side modifiers (right Command, right Option, right Control) that set a pending candidate directly, because the WebView cannot record a side-specific bare modifier
