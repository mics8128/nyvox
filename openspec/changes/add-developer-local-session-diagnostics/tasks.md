## 1. Backend Diagnostics

- [x] 1.1 Add an in-memory local diagnostics state with bounded session-event entries.
- [x] 1.2 Record only privacy-safe session metadata when developer mode is enabled.
- [x] 1.3 Clear and suppress local diagnostics when developer mode is disabled.
- [x] 1.4 Expose the local diagnostics timeline through the existing diagnostics DTO.

## 2. UI

- [x] 2.1 Add diagnostics DTO types for local session events.
- [x] 2.2 Render a developer diagnostics card for recent local session events without transcript content.
- [x] 2.3 Add a user-initiated copy action for the already-filtered local diagnostics JSON.

## 3. Verification

- [x] 3.1 Add focused backend tests for developer-mode gating and privacy filtering.
- [x] 3.2 Run Rust and UI validation relevant to the diagnostics changes.
- [x] 3.3 Validate the OpenSpec change strictly.
