## 1. OpenSpec

- [x] 1.1 Add proposal, design, tasks, and spec deltas for configurable WebRTC VAD.
- [x] 1.2 Validate the change and baseline specs with OpenSpec.

## 2. Backend

- [x] 2.1 Add persisted `VadBackend` settings with backward-compatible default `energy`.
- [x] 2.2 Add WebRTC VAD speech gate implementation with relaxed/normal/aggressive modes.
- [x] 2.3 Apply the selected backend to new capture sessions for final speech/no-speech gating while keeping cleanup active.
- [x] 2.4 Expose VAD backend in settings and diagnostics DTOs plus a save command.

## 3. Frontend

- [x] 3.1 Add developer-mode VAD backend selection to Input capture settings.
- [x] 3.2 Reorganize developer diagnostics into grouped, readable sections.
- [x] 3.3 Add i18n copy for the new capture control and diagnostics labels.

## 4. Verification

- [x] 4.1 Run focused Rust tests for `nyvox-core`.
- [x] 4.2 Run frontend build or type check.
- [x] 4.3 Run OpenSpec validation after implementation.
