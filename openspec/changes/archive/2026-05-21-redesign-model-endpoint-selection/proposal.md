## Why

Configuring recognition today is an API-integrator chore: the user must hand-type the endpoint base URL and the exact model id, save, then manually press a capability scan whose result is an opaque developer code (`batch+sse`). The app guesses nothing helpful and the detection itself is wrong in two ways we verified against the live OpenAI endpoint: (1) the realtime probe marks a model "realtime ✓" merely because the WebSocket *accepts* a session, but `gpt-4o-transcribe`/`mini`/`whisper-1` do **not** actually stream during speech unless `turn_detection` (server/semantic VAD) is on, while `gpt-realtime-whisper` streams continuously **only with VAD off** (it emits nothing with VAD); and (2) a single `model` field is forced to serve both batch and realtime, even though `gpt-realtime-whisper` is realtime-only and returns 404 on the batch endpoint — which silently breaks the WS→batch fallback. The result is a setup flow that is hard, misleading, and frequently picks the wrong path for the user.

## What Changes

- **Built-in OpenAI model catalog.** Ship a catalog of the known transcription models (`gpt-4o-mini-transcribe`, `gpt-4o-transcribe`, `whisper-1`, `gpt-realtime-whisper`) carrying the *measured* truth for each: which paths it supports (batch / SSE / realtime), the realtime session shape that actually streams (continuous vs server-VAD), latency/quality hints, and whether a batch fallback exists.
- **Model is chosen from a dropdown, not typed.** Populate it by intersecting the endpoint's live `GET /v1/models` with the catalog; each entry shows speed / streaming-tier so picking a model is picking an experience. Free-text remains for unknown/custom models.
- **One reactive "connect" cascade replaces save-then-scan.** Entering the API key automatically validates it and discovers models via `GET /v1/models` (one call = auth check + reachability + model list); the connection result is shown in plain language, not a code.
- **Two-layer capability resolution.** Known model ids resolve from the catalog with zero probing — and this holds even through a custom OpenAI-compatible proxy, because behavior follows the model, not the host. Only genuinely unknown model ids trigger a behavioral probe.
- **BREAKING: the realtime probe criterion is corrected.** "Realtime supported" now requires that a short paused test clip produces *incremental transcript deltas during speech*, discovered by trying candidate session shapes and recording which one streams — replacing the current "any WS event = realtime" check.
- **Persist a richer endpoint profile.** Store path support **plus** the working realtime session shape and whether a batch fallback is available, keyed to the endpoint/model it was measured against.
- **User picks the path when more than one is good.** When detection confirms both batch+SSE and realtime stream well, expose an experience choice ("穩定優先 / 即時優先") whose options only ever include paths that passed detection; default to the robust batch+SSE.
- **Realtime-only models get an explicit batch-fallback option.** When the selected model has no batch path (e.g. `gpt-realtime-whisper`), surface a fallback-model choice so a dropped WS session can still recover.
- **Traditional-Chinese recognition prompt is seeded by default.** All three transcription models return Simplified Chinese under `language=zh`; the default recognition prompt steers Traditional output.
- Remove the dead `backend` (OpenAiCompatible/LocalFuture) selector from the user surface.

## Capabilities

### New Capabilities
- `recognition-endpoint-profile`: the built-in model catalog, the two-layer capability resolution (catalog identity lookup vs behavioral probe), the persisted endpoint profile (supported paths + realtime session shape + batch-fallback availability keyed to the measured config), and the path-selection contract used by the runtime and UI.

### Modified Capabilities
- `recognition-connection-test`: the probe verifies *real incremental streaming* and discovers the working realtime session shape, instead of treating any WebSocket event as realtime support; its output populates the endpoint profile.
- `speech-recognition-engine`: recognition config/options carry the realtime session shape and separate realtime vs batch-fallback model roles; provider-capability classification records the streaming session shape and batch availability.
- `streaming-voice-input-performance`: the recognition path is selected from the persisted profile **and** the user's path preference, the realtime session shape is applied from the profile, and realtime-only models without a batch path are prevented from silently falling back.
- `voice-input-settings-shell`: recognition setup becomes a reactive flow (paste key → auto-validate + discover models), a catalog-backed model dropdown, a plain-language connection result, a path-preference control, and a lightweight custom-endpoint toggle.
- `voice-input-settings-diagnostics`: the persisted settings/diagnostics set gains the selected model from the catalog, the path preference, the batch-fallback model, and the persisted realtime session shape; diagnostics reflect the real profile.
- `voice-capture-session`: the silence short-circuit decides on the loudest analysis window rather than the whole-segment mean, so quiet/sparse speech is not dropped as "no speech".

### Post-implementation hardening
These were folded into the change so the runtime path the redesign chose actually works end-to-end:
- **Stale/unknown profile uses the robust batch path** instead of forcing the fragile realtime path (re-resolved on next connect).
- **Bounded commit-to-final wait** that defers to batch on timeout, and finalize that accepts a completion arriving before the commit acknowledgement (server-VAD ordering), so realtime finalize cannot hang.
- **Setup switches to the recommended discovered model** when the saved model is not in the account's `/v1/models`, so no profile is persisted for an unusable model.
- **Low-volume uploads are peak-normalized** toward a target with a capped gain.
- **Capture onset latency is reduced** by opening the mic before per-session setup so device warmup overlaps it.

## Impact

- `crates/nyvox-engine-openai/src/lib.rs` — model catalog data; `probe_capabilities`/`probe_realtime` rewritten to require incremental streaming and to report the working session shape and batch availability; realtime session config parameterized by shape.
- `crates/nyvox-core/src/settings/mod.rs` — endpoint profile model (paths + `realtime_shape` + `has_batch_fallback` + measured-against config), `fallback_model`, path preference; drop `backend` and the partial-transcript user toggle from the surfaced set; seed the Traditional-Chinese prompt default.
- `crates/nyvox-core/src/vad.rs` — silence decision uses the loudest analysis window's RMS (not the whole-segment mean), threshold relaxed for quiet mics.
- `crates/nyvox-engine-openai/src/lib.rs` — peak-normalize the WAV upload toward a target with a capped gain; `NYVOX_LOG`-gated SSE failure logging.
- `src-tauri/src/lib.rs` — `GET /v1/models` discovery command; reactive validate/connect command persisting the profile; `UiSettings`/`UiDiagnostics` carry catalog models, path preference, fallback model, realtime shape.
- `src-tauri/src/capture.rs` — path selected from profile + preference; realtime session opened with the profile's session shape; realtime-only models gated from batch fallback.
- `ui/src/settings/**`, `ui/src/lib/**` — provider/custom toggle, catalog model dropdown from `/v1/models`, reactive connection status, path-preference and fallback-model controls; onboarding runs the reactive cascade.
