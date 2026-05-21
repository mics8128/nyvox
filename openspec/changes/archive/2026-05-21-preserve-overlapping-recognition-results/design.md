## Context

The capture worker uses a generation counter to stop stale recognition threads from updating the HUD after a new session begins. That same counter also prevents older recognition from delivering final text, which loses dictated content when the user starts the next segment before the previous recognition completes.

## Goals / Non-Goals

**Goals:**

- Separate HUD/live-preview ownership from explicit cancellation.
- Let older in-flight recognition deliver final text after a newer session starts.
- Prevent stale partials, failures, and realtime fallback commands from corrupting the newer session.

**Non-Goals:**

- No queuing or reordering of final insertion beyond each recognition completing naturally.
- No provider protocol changes.
- No attempt to recover a stale realtime failure through the current capture buffer after a newer session has replaced that buffer.

## Decisions

- Keep the existing recognition generation as HUD ownership. A new session bumps it, so stale partials and terminal HUD updates do not overwrite the new session.
- Add a separate cancellation generation. Only explicit cancellation bumps it; final text delivery checks this counter before inserting.
- Tag realtime fallback commands with the originating HUD generation. If the worker has moved on, the fallback is ignored rather than using the newer session's buffer.

## Risks / Trade-offs

- [Risk] An older final result may insert while a newer recording is active. → Mitigation: this is preferable to losing text and matches the user's repeated-press expectation.
- [Risk] A stale realtime transport failure cannot batch-fallback once the worker buffer has been replaced. → Mitigation: ignore stale fallback commands to avoid recognizing the wrong audio; successful realtime finals are still delivered.
