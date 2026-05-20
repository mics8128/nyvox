## 1. Failure classification

- [x] 1.1 Add a helper that classifies a `StableErrorCode` as recoverable (WS disconnect/`Closed`, `RealtimeProtocolError`, append/commit/poll transport errors, `RealtimeUnavailable`, `RealtimeBackpressure`) vs terminal (`ConfigurationMissing`, `CredentialMissing`, realtime-model resolution errors)

## 2. Realtime worker defers instead of failing

- [x] 2.1 In `run_realtime_recognition`, on a recoverable transport failure (append/poll/commit/next_event `Err`, `next_event` `None` at commit, `Closed` event) stop emitting `emit_failure` and instead signal the capture `Worker` (e.g. `CaptureCommand::RealtimeFailed { code }` on `control_tx`), then return
- [x] 2.2 Keep emitting terminal `emit_failure` only for non-recoverable codes

## 3. Capture worker drives the fallback

- [x] 3.1 Handle the new `RealtimeFailed`/degraded signal in `Worker`: record degradation, drop `realtime_tx`, and keep buffering if still recording
- [x] 3.2 In `finish_recording`, ensure the degraded/recoverable path runs `spawn_recognition` against the buffered segment (covers both mid-recording and at-release failures)
- [x] 3.3 Confirm `recognition_gen` guarantees a single terminal outcome (realtime defers, batch completes the same `gen`)

## 4. Quiet HUD presentation

- [x] 4.1 Do not dispatch `failed-with-text` on recoverable fallback; keep `recognizing`
- [x] 4.2 Soften `dispatch_downgraded` to at most a faint hint (drop the verbose "non-optimized path" sentence)
- [x] 4.3 Ensure `failed-with-text` (recovery card) is only reached on terminal failure or batch-fallback failure, preserving the last partial when available

## 5. Verify

- [x] 5.1 Add/extend a unit test that a recoverable realtime failure routes to the batch path and yields a single terminal outcome (no double HUD write)
- [x] 5.2 Add/extend a unit test that a non-recoverable failure (missing credential/config) fails directly without a batch attempt
- [x] 5.3 `cargo test -p` for the affected crate(s) passes
