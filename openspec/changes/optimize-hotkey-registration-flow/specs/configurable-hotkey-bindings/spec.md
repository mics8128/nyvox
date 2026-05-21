## MODIFIED Requirements

### Requirement: Binding capture and validation
The settings UI SHALL let the user record, validate, and reset the activation binding without hand-writing syntax, giving live feedback while capture is active and validating the captured candidate at capture time.

#### Scenario: Capture a binding
- **WHEN** the user starts hotkey capture and presses a supported key or standard chord
- **THEN** the system records only that candidate binding, stops capture, and shows the normalized label before saving

#### Scenario: Live capture feedback
- **WHEN** capture is active and the user is pressing or holding keys that have not yet completed a binding
- **THEN** the system shows the in-progress chord as it is being pressed, on both the WebView capture path and the native capture path, before the candidate is finalized

#### Scenario: Candidate validated at capture time
- **WHEN** capture completes with a reserved or unsupported candidate
- **THEN** the system reports the specific reserved/unsupported reason immediately after capture, without requiring the user to press save to learn it, and does not record it as a saveable candidate

#### Scenario: Binding cannot be observed
- **WHEN** the user presses a hardware or driver-handled key that the platform cannot observe
- **THEN** the system leaves the saved binding unchanged and explains that the key was not observable

#### Scenario: Reset to default
- **WHEN** the user resets the hotkey binding
- **THEN** the system restores the platform default binding and re-registers activation with the appropriate backend

## ADDED Requirements

### Requirement: Low-level binding permission pre-check
The system SHALL pre-check the platform low-level input permission before attempting to register a low-level (for example `CapsLock`-prefix) activation binding, instead of failing only after a registration attempt.

#### Scenario: Permission present
- **WHEN** the user saves a low-level candidate and the platform low-level input permission is already granted
- **THEN** the system proceeds to register the binding through the low-level activation module

#### Scenario: Permission missing
- **WHEN** the user saves a low-level candidate and the platform low-level input permission is missing
- **THEN** the system keeps the previously saved binding unchanged and shows a remediation message that points the user to grant the required permission before retrying

#### Scenario: Standard chord skips pre-check
- **WHEN** the user saves an ordinary standard-shortcut chord that does not require the low-level backend
- **THEN** the system does not require the low-level input permission and registers through the standard shortcut backend
