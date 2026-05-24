## 1. Runtime Path Contract

- [x] 1.1 Extract or reuse a shared helper that selects the same test path real recognition would use from the explicit channel setting.
- [x] 1.2 Define the settings-side test result payload with tested path, model role, warnings, and stable error code.

## 2. Backend Test Implementation

- [x] 2.1 Add a backend command that saves submitted settings/key, loads credential/settings, and runs one bounded runtime-path API request.
- [x] 2.2 Implement batch/SSE testing with a small synthetic canonical audio segment.
- [x] 2.3 Implement realtime testing with saved realtime shape, synthetic audio append, commit, and terminal response handling.
- [x] 2.4 Remove fallback batch recovery from the runtime path so failures stay on the configured channel.
- [x] 2.5 Persist only the capability actually proven by the successful test path.
- [x] 2.6 Keep model discovery separate from capability/profile persistence.

## 3. Frontend Integration

- [x] 3.1 Replace the current provider setup sequence with the new explicit runtime-path test command.
- [x] 3.2 Show step-labeled progress and path-specific success/failure copy.
- [x] 3.3 Keep field edits settings-only and prevent blur/model/channel changes from auto-running provider tests.
- [x] 3.4 Remove fallback model controls from the settings page and re-layout provider/channel/model parameters as settings.

## 4. Verification

- [x] 4.1 Run OpenSpec validation.
- [x] 4.2 Run focused Rust tests and frontend build.
- [x] 4.3 Manually verify default OpenAI and custom endpoint behavior where credentials are available.
