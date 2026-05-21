## 1. Backend

- [x] 1.1 Add `text: Option<String>` to `UiLocalSessionDiagnosticEvent` and populate it from the session payload in `record_session_event` (dev-gated recorder; cleared on developer-mode-off).

## 2. Frontend

- [x] 2.1 Add `text: string | null` to the TS `UiLocalSessionDiagnosticEvent`.
- [x] 2.2 Render the transcript text per event in the developer Diagnostics timeline.

## 3. Privacy guard

- [x] 3.1 Confirm the text exists only in the in-memory developer timeline: not in privacy-safe diagnostics, not persisted, not uploaded; copy emits only the already-filtered dev timeline.

## 4. Validation

- [x] 4.1 `cargo check -p nyvox-tauri` and `tsc --noEmit` clean.
- [x] 4.2 Run `openspec validate add-dev-transcript-diagnostics --strict`.
