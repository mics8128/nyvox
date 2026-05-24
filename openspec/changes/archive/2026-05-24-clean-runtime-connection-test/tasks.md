## 1. Provider Settings Behavior

- [x] 1.1 Ensure provider field edits save configuration only and never trigger a connection test.
- [x] 1.2 Ensure provider mode and model selection behave as settings changes, not auto-probes.

## 2. Explicit Test Implementation

- [x] 2.1 Replace the connection test path with one explicit setup sequence: settings save, optional key save, settings readback, and OpenAI model discovery.
- [x] 2.2 Remove the settings button's provider capability persistence from the test path.
- [x] 2.3 Keep provider network behavior in real dictation and separate diagnostics, not in the settings button.
- [x] 2.4 Keep the settings UI bounded so `checking` exits with success, failure, or timeout.

## 3. Documentation and Verification

- [x] 3.1 Document the current voice-input flow from activation through insertion for cleanup follow-up.
- [x] 3.2 Run OpenSpec validation and focused Rust/frontend checks.
