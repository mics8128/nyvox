## ADDED Requirements

### Requirement: macOS AutoInsert uses direct Unicode event insertion first
The system SHALL treat macOS AutoInsert as a direct insertion flow that attempts CGEvent Unicode text insertion before any clipboard-mediated recovery path.

#### Scenario: Direct macOS insertion succeeds
- **WHEN** final text is ready, Nyvox runs on macOS, the target is external, and AutoInsert is allowed
- **THEN** Nyvox inserts the text through the direct Unicode event path, reports success, and does not read, write, snapshot, restore, or otherwise mutate the clipboard

#### Scenario: Direct macOS insertion blocked
- **WHEN** direct macOS insertion is blocked by missing Accessibility permission, Secure Input, unavailable target, or another stable platform error
- **THEN** Nyvox preserves the final text, reports a stable failure, and shows recovery actions instead of silently copying to the clipboard

#### Scenario: User-initiated macOS recovery
- **WHEN** the user explicitly chooses copy or retry after macOS AutoInsert failure
- **THEN** copy writes the preserved text to the clipboard intentionally, and retry may use pasteboard plus paste with save/restore isolation

### Requirement: macOS insertion path diagnostics
The system SHALL record the macOS insertion path used for each final text attempt without storing inserted text or clipboard payloads.

#### Scenario: Direct path recorded
- **WHEN** macOS direct Unicode event insertion is attempted
- **THEN** diagnostics record the adapter path as direct Unicode event insertion, the elapsed time, and the success or stable failure category without transcript content

#### Scenario: Clipboard recovery path recorded
- **WHEN** the user invokes a clipboard copy or pasteboard retry recovery action
- **THEN** diagnostics record that the clipboard path was user-initiated and include save/restore counters when applicable without storing clipboard contents

#### Scenario: Clipboard not used by AutoInsert success
- **WHEN** macOS AutoInsert succeeds through direct insertion
- **THEN** diagnostics show no clipboard save, restore, paste, or implicit handoff activity for that session

### Requirement: macOS insertion compatibility verification
The system SHALL maintain manual compatibility evidence for representative macOS text targets before treating the macOS AutoInsert path as release-ready.

#### Scenario: Representative app matrix
- **WHEN** macOS release readiness is evaluated
- **THEN** verification records direct insertion behavior for Safari text fields, Notes, Slack or another Electron chat app, VS Code, and Terminal

#### Scenario: Known incompatible target
- **WHEN** a target app ignores or rejects direct Unicode event insertion
- **THEN** the compatibility record documents the failure mode and Nyvox preserves the final text for recovery rather than claiming successful insertion
