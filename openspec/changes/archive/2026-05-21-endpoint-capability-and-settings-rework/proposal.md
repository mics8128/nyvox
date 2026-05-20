## Why

Today the app guesses the recognition path every session (it always tries realtime then falls back) and shows fabricated diagnostics: `provider_capability` is hardcoded `batch+sse`, `optimized_streaming_status` only reflects whether config is filled, `network_reachable` is always true, and `last_session_status` is always `none`. The capability "probe" never actually tests realtime — only the manual smoke test does, and its result is thrown away. Meanwhile the settings UI surfaces implementation trivia (upload encoder, insertion internals, static capture limits) and shows several "settings" (output mode, partial transcripts, language, activation mode) that are display-only and cannot be changed. The result is a settings surface that is both misleading and cluttered.

This change makes endpoint detection authoritative and one-shot: scan supported modes once (at onboarding / on config change / on demand), persist the result, and let the runtime use the stored capability instead of re-probing every time. It also reviews the whole settings/onboarding surface, removes everything a normal user does not need into a developer-mode-gated view, and makes the genuinely user-facing preferences real and simple.

## What Changes

- **Capability scan detects realtime too.** Extend the endpoint scan to probe batch, SSE, **and** realtime (WS append/commit) in one action, classifying the endpoint as `batch-only` / `batch+sse` / `realtime`. Run it during onboarding and whenever endpoint/model/key changes, plus a manual "re-scan".
- **Persist the detected capability and reuse it.** Store the scan result (supported modes + the config it was measured against). The runtime picks the recognition path from the stored capability — realtime when supported, otherwise the batch path directly — instead of always attempting realtime per session. (The runtime WS→batch fallback from `realtime-recognition-fallback` still covers unexpected mid-session failures.)
- **Live preview follows capability, not a setting.** Remove the partial-transcript toggle; the HUD shows live preview iff the detected capability supports streaming/realtime. "設定越簡單越好".
- **Diagnostics tell the truth.** Replace hardcoded `provider_capability` / `optimized_streaming_status` / `network_reachable` / `last_session_status` with the persisted scan result and real measured values; remove fields that cannot be made real.
- **Developer mode gates everything non-essential.** Add a `developer_mode` setting (default off). With it off, the user sees only what they need; with it on, the Diagnostics section and advanced fields (credential source, upload encoder, realtime endpoint/model, network internals, capability scan details, smoke test) are revealed.
- **Slim the settings IA.** Recognition keeps endpoint/model/API-key plus a new free-text **Prompts** field (the recognition `prompt`, pre-seeded with a language hint as its placeholder — clearing it sends no language hint; this replaces the language enum). Input exposes hotkey and an **editable** activation mode. Output keeps the output-mode display. Remove static implementation notes (insertion internals, fixed capture limits) from the default view.

## Capabilities

### New Capabilities
<!-- None: this hardens and reworks existing capabilities. -->

### Modified Capabilities
- `recognition-connection-test`: the scan probes realtime as well as batch/SSE in one action, and the detected capability is persisted and reused.
- `streaming-voice-input-performance`: the recognition path and live-preview availability are chosen from the persisted capability rather than attempted per session.
- `voice-input-settings-diagnostics`: settings set changes (drop partial-transcript & language profile, add recognition prompt and developer-mode flag); diagnostics reflect real persisted/measured values; advanced diagnostics gated behind developer mode.
- `voice-input-settings-shell`: slimmed section IA, developer-mode-gated advanced surfaces, editable activation mode, and a recognition Prompts field.

## Impact

- `crates/nyvox-engine-openai/src/lib.rs` — `probe_capabilities` extended to also attempt a realtime WS append/commit and report `realtime_supported`.
- `crates/nyvox-core/src/settings/mod.rs` — persist detected capability (+ the config it was measured against), `developer_mode`, recognition `prompt`; remove the partial-transcript and language-profile user settings from the surfaced set (keep an internal default for post-processing).
- `src-tauri/src/lib.rs` — capability scan command persists results; `UiDiagnostics` reads real/persisted values; new save commands for activation mode and prompt; `UiSettings` adds `developer_mode` and `prompt`.
- `src-tauri/src/capture.rs` — `begin_recording` selects realtime vs batch from the persisted capability; preview gating follows capability.
- `ui/src/settings/**` — slimmed sections, developer-mode gate, Prompts field, editable activation mode, capability scan UI; onboarding runs the scan.
