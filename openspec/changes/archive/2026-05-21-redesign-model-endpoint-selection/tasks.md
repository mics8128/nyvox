## 1. Engine: model catalog & corrected detection

- [x] 1.1 Add a built-in OpenAI model catalog in `nyvox-engine-openai` (entries for `gpt-4o-mini-transcribe`, `gpt-4o-transcribe`, `whisper-1`, `gpt-realtime-whisper`) carrying supported paths, realtime session shape (`continuous`/`server-vad`), batch-fallback flag, and speed/quality + recommended-default hints
- [x] 1.2 Add a `GET /v1/models` discovery call returning the endpoint's model ids (auth + reachability + list in one request)
- [x] 1.3 Parameterize the realtime session by an explicit shape (`continuous` manual-commit vs `server-vad`) instead of trying all `REALTIME_SESSION_SHAPES` every session
- [x] 1.4 Rewrite `probe_capabilities`: batch → distinguish 200 vs 404 (realtime-only); SSE → require real `text/event-stream` delta events (whisper-1 silent-ignore = no-SSE)
- [x] 1.5 Rewrite `probe_realtime`: stream a short paused probe clip, try candidate shapes, accept realtime only when transcript deltas arrive during the clip, and return the working shape
- [x] 1.6 Replace `ProviderCapabilityReport`/classification with a report carrying per-path support + realtime shape + has-batch-fallback (drop the realtime⊇batch ladder assumption)
- [x] 1.7 Engine accepts a primary realtime model and a separate batch-fallback model; remove the single-model-serves-both-roles coupling

## 2. Core: endpoint profile & settings model

- [x] 2.1 Replace `DetectedCapability` enum with an `EndpointProfile` (supported paths, `realtime_shape`, `has_batch_fallback`, `measured_endpoint`/`measured_model`) in `crates/nyvox-core/src/settings`
- [x] 2.2 Add settings fields: `fallback_model`, recognition `path_preference`, and persist the profile; generalize `capability_endpoint`/`capability_model` into the profile's measured-against keys
- [x] 2.3 Update `fresh_capability()`-style staleness to operate on the profile; older settings files parse with defaults and a stale profile
- [x] 2.4 Remove `backend` (OpenAiCompatible/LocalFuture) from the surfaced settings set; seed the recognition prompt default with a Traditional-Chinese hint
- [x] 2.5 Update `SettingsFile` (de)serialization for the new fields with backward-compatible parsing; update settings unit tests

## 3. Tauri: discovery, reactive connect, profile persistence

- [x] 3.1 Add a `discover_models` command (wraps `GET /v1/models`) returning ids intersected with the catalog plus catalog metadata
- [x] 3.2 Rework the connection command into a reactive resolve: catalog lookup for known ids (zero probe), behavioral probe for unknown ids; persist the resulting profile; return a plain-language result
- [x] 3.3 Add commands to save `path_preference` and `fallback_model`
- [x] 3.4 Extend `UiSettings`/`UiDiagnostics` with primary/fallback model, path preference, supported paths, realtime shape, profile-stale flag; remove fabricated capability fields
- [x] 3.5 Update `ui/src/lib/api.ts` + `types.ts` to match the new commands and shapes

## 4. Capture runtime: path & shape selection

- [x] 4.1 Select the recognition path from the profile + `path_preference` (default robust batch+SSE; realtime only when proven)
- [x] 4.2 Open the realtime session with the profile's recorded session shape
- [x] 4.3 Route batch fallback through `fallback_model` for realtime-only primaries; report a text-preserving terminal failure when no fallback exists
- [x] 4.4 Make live-preview availability follow the selected path

## 5. UI: reactive recognition setup

- [x] 5.1 Replace the free-text model field with a catalog-backed dropdown populated from `discover_models` (speed/streaming-tier labels, recommended default)
- [x] 5.2 Make the API-key field reactively validate + discover (debounced); show a live status pill and plain-language connection result
- [x] 5.3 Add the OpenAI / custom-endpoint lightweight toggle (custom reveals URL + optional key)
- [x] 5.4 Add the experience path-preference control, shown only when >1 path is proven; default robust
- [x] 5.5 Add the batch-fallback model control, shown only for realtime-only primary models
- [x] 5.6 Wire onboarding's recognition step to the same reactive cascade so it persists a profile
- [x] 5.7 Remove the manual "save then scan" affordance and the dead developer-only capability code display in favor of the plain-language result

## 6. Validation

- [x] 6.1 `cargo test --workspace` and `cargo check --workspace` pass (0 warnings); cover catalog lookup, profile staleness, realtime-only no-fallback, and SSE-vs-silent-ignore classification
- [x] 6.2 `pnpm --dir ui build` type-checks; manual onboarding happy path (paste key → dropdown → plain result) works against OpenAI
- [x] 6.3 `openspec validate redesign-model-endpoint-selection --strict` passes
- [x] 6.4 Update `crates/nyvox-engine-openai/examples/capability_dev_probe.rs` to report the new profile shape (paths + realtime shape + fallback)

## 7. Post-implementation hardening (make the chosen path work end-to-end)

- [x] 7.1 Stale/unknown profile uses the robust batch path instead of forcing realtime (re-resolve on next connect)
- [x] 7.2 Bound the commit-to-final realtime wait and defer to batch on timeout; finalize when a completion arrives before the commit acknowledgement (server-VAD ordering)
- [x] 7.3 Setup switches to the recommended discovered model when the saved model is absent from the account's `/v1/models`
- [x] 7.4 Peak-normalize low-volume uploads toward a target with a capped gain; add `NYVOX_LOG`-gated SSE failure logging; fix the stale StreamingFailed message
- [x] 7.5 Reduce capture onset latency by opening the mic before per-session setup
- [x] 7.6 VAD silence decision uses the loudest analysis window (not whole-segment mean) so quiet/sparse speech is not dropped
- [x] 7.7 Rename the Recognition section to Provider; align UI copy (English labels / Chinese hints); OpenAI dropdown filtered to catalog; custom endpoints use manual model entry
