## 1. SSE streaming correctness

- [x] 1.1 Derive the SSE event type from the `data:` JSON `type` when no `event:` line is present (`sse_event_type` in the engine), keeping `event:` support
- [x] 1.2 Add a regression test driving the real OpenAI data-only SSE shape (deltas + done in JSON) to assert non-empty completion
- [x] 1.3 Recover a `StreamingFailed` SSE attempt over the plain batch path in `run_recognition`

## 2. HUD display

- [x] 2.1 Position the HUD on the monitor under the cursor (`monitor_under_cursor`), falling back to current/primary
- [x] 2.2 Mark the HUD visible on all workspaces + always-on-top at setup so it floats over full-screen Spaces (macOS)

## 3. Audio cue

- [x] 3.1 Play a start cue on the recording transition and a stop cue on recognition/empty, gated to real state transitions (native `afplay` on macOS)

## 4. Validation

- [x] 4.1 `cargo check --workspace` (0 warnings) and `cargo test --workspace` pass; new SSE data-only test included
- [x] 4.2 `openspec validate --strict` passes
