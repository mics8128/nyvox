## Context

Provider setup should behave like settings: changing endpoint, model, provider mode, or API key saves configuration and marks the connection state as needing an explicit test. It should not run network probes from blur handlers, provider toggles, or model selection.

The previous connection flow became too broad: save, model discovery, capability resolution, runtime-path verification, and UI progress were coupled. That made the test harder to reason about and easier to leave stuck even when real dictation worked.

## Goals / Non-Goals

**Goals:**
- Make connection testing a button-only action.
- Make the button run the setup sequence explicitly: save settings, optionally save key, read settings back, and discover OpenAI models.
- Keep the UI bounded so "connecting" always exits with success, failure, or timeout.
- Keep real dictation on the existing runtime connection path while provider capability/audio probing remains out of the settings form.

**Non-Goals:**
- Automatically discover models while the user edits provider settings.
- Send provider transcription requests, open realtime sessions, or run full runtime-path smoke tests from the settings form.
- Replace the separate diagnostics realtime smoke test.

## Decisions

- Field changes call only save commands. They clear old test results and show "saved, test when ready."
- The Test button saves endpoint/model/provider mode, saves a typed API key when present, reads settings back, and runs `/v1/models` discovery for the OpenAI provider path.
- The settings button does not write endpoint capability profiles. Profiles remain owned by runtime/diagnostic paths that actually prove provider behavior.
- Progress copy names the current step so a future hang is attributable to settings save, key save, settings readback, or discovery.

## Risks / Trade-offs

- The settings test no longer proves provider transcription or realtime behavior. Mitigation: normal dictation still exercises the real provider connection, and diagnostics can keep provider-specific smoke tests separate.
- Model discovery is explicit-button only. Custom endpoints keep manual model entry and skip discovery because proxies may not implement `/v1/models`.
