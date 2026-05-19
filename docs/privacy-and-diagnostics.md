# Privacy and diagnostics

Nyvox MVP sends captured audio to the configured OpenAI-compatible endpoint for recognition. The HUD, onboarding, and settings display the sanitized endpoint host so the user can verify where audio is sent.

## API keys

API keys are stored through the Tauri keyring plugin, backed by the platform keychain on macOS. Plain settings files must not contain API keys. If keychain storage is unavailable, Nyvox refuses to persist the key and surfaces `CredentialStorageUnavailable` rather than falling back to plain config.

For development, `NYVOX_API_KEY` may supply a credential. UI diagnostics show an environment credential-source badge and never write this value to disk.

## Diagnostics scope

Default diagnostics include technical metadata only:

- Permission status: microphone, Accessibility, Input Monitoring
- Sanitized endpoint host
- Provider capability classification
- Selected model and upload encoder
- Encoded payload size
- Stage timings: capture, upload encoding, recognition, post-processing, insertion
- First-delta latency for SSE
- Stable error codes and remediation hints

Default diagnostics exclude:

- API keys
- Raw audio
- Target application text body
- Clipboard payload contents

Debug audio retention is off by default and remains a future/disabled surface until an explicit retention UX and disclosure exist.
