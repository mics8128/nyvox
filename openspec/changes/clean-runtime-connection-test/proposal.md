## Why

The provider settings form currently mixes configuration changes with connection probing, which can leave the UI stuck in an in-progress state even when real dictation works. The connection button should be explicit and should run only the settings/setup sequence needed before real recognition, without auto-probing provider capability during field edits.

## What Changes

- Treat provider fields as settings: edits persist endpoint/model/key/provider mode but never auto-run a connection test.
- Rework the connection action into an explicit sequence: save endpoint/model/provider mode, optionally save a typed API key, read settings back, and run model discovery for the OpenAI provider path.
- Keep the settings UI bounded: every connection attempt exits the in-progress state with success, failure, or timeout copy.
- Document the current voice-input flow so future cleanup work has an accurate map of activation, capture, recognition, fallback, insertion, and diagnostics.

## Capabilities

### New Capabilities

### Modified Capabilities
- `recognition-connection-test`: connection testing must be explicit and must not auto-probe during settings edits. The current test verifies the provider setup sequence only.

## Impact

- Affected backend commands: `save_recognition_settings`, `save_api_key`, `get_voice_input_settings`, `discover_models`.
- Affected frontend state: Recognition settings/onboarding connection pill behavior in `ui/src/settings/RecognitionForm.tsx`.
- Affected docs/specs: OpenSpec delta and implementation task list for the connection workflow.
