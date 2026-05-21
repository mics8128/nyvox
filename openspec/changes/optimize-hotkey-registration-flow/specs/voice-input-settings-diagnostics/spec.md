## ADDED Requirements

### Requirement: Low-level hotkey permission pre-check is reported
The diagnostics surface SHALL report the result of the low-level hotkey permission pre-check so the user can see why a low-level binding was or was not registered, without exposing sensitive data.

#### Scenario: Pre-check remediation surfaced
- **WHEN** a low-level binding save is blocked because the platform low-level input permission is missing
- **THEN** diagnostics report a stable remediation code indicating the missing permission rather than a generic registration failure

#### Scenario: Pre-check not applicable
- **WHEN** the active binding is an ordinary standard-shortcut chord that does not require the low-level backend
- **THEN** diagnostics do not report a low-level permission remediation for it
