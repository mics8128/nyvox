# voice-text-insertion-runtime Specification

## Purpose
Defines how final recognized text is delivered to the active application or clipboard after recognition completes.

## Requirements
### Requirement: Recognized text is inserted into the active application
The system SHALL insert the final recognized text into the active application using the platform insertion adapter, according to the configured output mode.

#### Scenario: Auto-insert mode
- **WHEN** output mode is auto-insert and a non-empty final transcript is produced
- **THEN** the runtime inserts the text into the active input target via the platform adapter and the HUD shows an inserted success state

#### Scenario: Clipboard-only mode
- **WHEN** output mode is clipboard-only and a non-empty final transcript is produced
- **THEN** the runtime copies the text to the clipboard, the HUD shows a copied success state, and no synthetic typing is performed

#### Scenario: Empty transcript
- **WHEN** the final transcript is empty
- **THEN** the runtime performs no insertion and the HUD shows a non-error empty outcome

### Requirement: Insertion never targets Nyvox's own windows
The system SHALL prevent inserting recognized text back into Nyvox's own settings or HUD windows.

#### Scenario: A Nyvox window is frontmost at insertion time
- **WHEN** insertion is about to occur and a Nyvox window (settings or HUD) holds focus
- **THEN** the runtime treats the target as a Nyvox window and forces clipboard-only output instead of typing into Nyvox itself

#### Scenario: An external application is frontmost
- **WHEN** insertion occurs while an external application holds focus
- **THEN** the runtime uses the configured output mode unchanged

### Requirement: Secure input fields and insertion failures preserve text
The system SHALL preserve the final text and offer recovery when insertion cannot proceed.

#### Scenario: Secure input field active
- **WHEN** auto-insert is attempted while a secure input field is active
- **THEN** the runtime aborts automatic insertion with a stable secure-input error, preserves the final text, and the HUD shows a recovery surface

#### Scenario: Insertion fails for another reason
- **WHEN** insertion fails for a reason other than secure input
- **THEN** the HUD shows a recovery surface with the preserved final text and a stable, human-readable error

#### Scenario: Recovery copy and retry
- **WHEN** the user invokes copy or retry on the recovery surface
- **THEN** copy places the preserved text on the clipboard, and retry performs a user-initiated clipboard-paste fallback with clipboard save/restore isolation

### Requirement: Cancellation prevents insertion
The system SHALL NOT insert text for a session that was cancelled or superseded.

#### Scenario: Cancelled before insertion completes
- **WHEN** the user cancels or starts a new session before the recognized text is inserted
- **THEN** the runtime discards the result and performs no insertion
