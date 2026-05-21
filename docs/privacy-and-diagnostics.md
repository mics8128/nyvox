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
- macOS insertion path: direct Unicode event insertion, explicit copy recovery, or pasteboard retry fallback
- Clipboard save/restore counters for explicit pasteboard retry fallback
- First-delta latency for SSE
- Stable error codes and remediation hints

Default diagnostics exclude:

- API keys
- Raw audio
- Target application text body
- Clipboard payload contents

Debug audio retention is off by default and remains a future/disabled surface until an explicit retention UX and disclosure exist.

## macOS insertion paths

Normal macOS dictation uses AutoInsert first. The primary path posts a Unicode keyboard event through CoreGraphics and does not use the clipboard when it succeeds. If direct insertion is blocked or fails, Nyvox preserves the final text and shows recovery actions. Clipboard writes happen only when the user explicitly copies the preserved text or invokes retry insertion, where the pasteboard fallback snapshots and restores clipboard contents within a bounded window.
