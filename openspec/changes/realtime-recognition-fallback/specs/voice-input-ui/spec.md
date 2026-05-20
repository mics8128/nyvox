## ADDED Requirements

### Requirement: Recoverable recognition failures recover silently
The HUD SHALL present a recoverable recognition transport failure as a continuation of recognition rather than as an error, reserving the failure recovery card for genuinely terminal outcomes.

#### Scenario: Recoverable realtime failure during a session
- **WHEN** the realtime recognition transport fails recoverably and the system falls back to batch recognition of the buffered audio
- **THEN** the HUD remains in the recognizing state and does not show the failure recovery card
- **AND** any user-facing degradation hint is faint and minimal, consistent with the text-first HUD

#### Scenario: Fallback succeeds
- **WHEN** the batch fallback produces final text after a recoverable realtime failure
- **THEN** the HUD shows the success outcome as it would for any successful session, with no error surface

#### Scenario: Total failure after fallback
- **WHEN** the batch fallback also fails, or the original failure was non-recoverable
- **THEN** the HUD shows the failure recovery card, preserving the last partial transcript when available
