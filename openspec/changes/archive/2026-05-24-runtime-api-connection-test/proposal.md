## Why

The provider setup button now reliably runs the settings/key/model-discovery sequence, but it still does not prove that the configured endpoint will work for actual voice recognition. The next step is to make the explicit Test action run one real API check using the same request construction and path selection that a real dictation session will use, while keeping provider edits as settings-only changes.

## What Changes

- Keep provider fields settings-style: edits save endpoint/model/key/provider mode and never auto-test.
- Change the explicit Test action to run a bounded real recognition API request after settings are saved.
- Use the same runtime inputs as dictation: endpoint, credential, primary model, explicit channel setting, prompt/language, context-title sharing policy, endpoint profile, and upload encoder selection.
- Remove automatic capability detection from field edits and setup cascades; capability/profile changes happen only from explicit Test or actual runtime results.
- Remove the batch fallback recognition route from provider testing and normal voice recognition for now; configured channel must be the channel used.
- Report which runtime path was tested: batch, SSE, or realtime.

## Capabilities

### New Capabilities

### Modified Capabilities
- `recognition-connection-test`: explicit connection testing should execute the actual runtime recognition path instead of only setup/discovery or automatic capability probing.
- `recognition-endpoint-profile`: endpoint profiles should be updated only from explicit runtime-path tests or actual runtime observations, not from automatic field-edit probing.

## Impact

- Affected backend commands: provider setup/test commands in `src-tauri/src/lib.rs`.
- Affected runtime helpers: shared request construction with `build_engine_config`, runtime recognition path selection, and endpoint profile persistence.
- Affected frontend state: `ui/src/settings/RecognitionForm.tsx` progress/result handling and provider settings behavior.
- Affected docs/specs: connection-test, endpoint-profile, and voice-input flow documentation.
