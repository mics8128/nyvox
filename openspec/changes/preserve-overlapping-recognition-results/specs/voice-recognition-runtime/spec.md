## MODIFIED Requirements

### Requirement: Recognition failures and cancellation are handled
The system SHALL handle recognition errors and user cancellation without losing displayed partial text or leaving the HUD stuck.

#### Scenario: Recognition fails after partials
- **WHEN** recognition fails after partial text was shown
- **THEN** the HUD preserves the last partial text and reports a stable recognition error without claiming success

#### Scenario: Recognition fails before any text
- **WHEN** recognition fails before any transcript is produced
- **THEN** the HUD reports a stable error (e.g., auth, network, timeout) and returns to idle on dismissal

#### Scenario: Cancelled during recognition
- **WHEN** the user explicitly cancels while recognition is in flight
- **THEN** the in-flight recognition result is discarded and does not update the HUD

#### Scenario: New session starts during recognition
- **WHEN** the user starts a new voice session while an earlier recognition is still in flight
- **THEN** the earlier recognition remains allowed to deliver its final text, while its partials and terminal HUD states do not overwrite the newer session's HUD
