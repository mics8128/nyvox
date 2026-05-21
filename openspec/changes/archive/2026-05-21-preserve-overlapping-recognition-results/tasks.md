## 1. Recognition Overlap Handling

- [x] 1.1 Separate HUD/live-preview ownership from explicit cancellation.
- [x] 1.2 Allow older in-flight recognition to deliver final text after a newer session starts.
- [x] 1.3 Suppress stale partials, stale terminal HUD updates, and stale realtime fallback commands.

## 2. Verification

- [x] 2.1 Add focused tests for generation/cancellation behavior.
- [x] 2.2 Run focused Rust tests for overlap and realtime failure routing.
- [x] 2.3 Validate the OpenSpec change strictly.
