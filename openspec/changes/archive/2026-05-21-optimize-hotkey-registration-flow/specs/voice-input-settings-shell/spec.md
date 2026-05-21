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

#### Scenario: Record a bare right-side modifier on macOS
- **WHEN** a macOS user records a single right-side modifier (right Command, right Option, or right Control) in the binding field
- **THEN** the field captures it as that side-specific modifier and shows a side-specific label (e.g. 右 Command), while a multi-key chord normalizes its modifiers to the generic standard-shortcut form
