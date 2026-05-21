## Context

Nyvox currently has only a coarse focus concept (`ExternalApplication` vs `NyvoxWindow`) used near final insertion time. That is too late for context capture because the HUD/settings windows may already be visible and the target app may have changed. The app also already has a recognition prompt path, but prompt compatibility differs by provider path: batch and SSE multipart transcription accept `prompt`, realtime `server-vad` accepts a transcription prompt, and realtime `continuous` / manual-low-delay intentionally omits prompt fields because some models reject them.

The product goal is deliberately narrow: capture enough foreground context for debugging and lightweight model biasing, without reading user documents or trying to classify the user's task. The first useful signal is the current foreground window title, sent verbatim as a short context fragment when the active recognition path can carry prompts.

## Goals / Non-Goals

**Goals:**

- Snapshot the active application/window once at recording start.
- Capture only L1/L2 metadata: app name, bundle id or executable identity, pid, window title, focused element role/subrole when available, status, and fallback reason.
- Build a neutral context prompt from the foreground app name + window title when active-title sharing is enabled: a lead line followed by `App: <app>` / `Title: <title>`.
- Send the title context on batch, SSE, and realtime `server-vad`; omit it on realtime `continuous` / manual-low-delay and explain why in diagnostics.
- Show developer diagnostics for both the captured context and the exact prompt fragment sent.
- Degrade without blocking dictation when platform APIs, permissions, or titles are unavailable.

**Non-Goals:**

- Querying URL APIs, page contents, selected text, cursor-near text, clipboard contents, or document snippets. Window titles are the only target text considered by this change; they may naturally contain sensitive strings, so remote title sharing is controlled and disclosed.
- Inferring task type, app category, tone, or instructions such as "write as a PR comment".
- Making `gpt-realtime-whisper` / continuous realtime accept prompts.
- Adding full Windows UI Automation focused-control support in the first pass unless the lightweight window/class metadata is insufficient.
- Persisting target application text outside bounded developer diagnostics.

## Decisions

1. **Snapshot at recording start, not final insertion.**  
   The capture worker should request active context during `begin_recording`, before the HUD can become the apparent target. Because microphone startup is latency-sensitive, context capture must be best-effort and fast. If it cannot complete promptly, the session proceeds with `unavailable` context.

2. **Use a platform adapter boundary.**  
   Add `active_application_context()` behind `src-tauri/src/platform.rs`, implemented in `nyvox-platform-macos` and `nyvox-platform-windows`, with an unsupported-platform fallback. This keeps AppKit/Accessibility and Win32 details out of the capture runtime.

3. **Represent context in core DTOs.**  
   Add core-owned structs such as `ActiveApplicationContext`, `FocusedElementContext`, `ContextCaptureStatus`, `PromptContextDelivery`, and omission/status enums. Tauri/UI DTOs should mirror these rather than using ad hoc JSON maps.

4. **App-and-title prompt fragment.**  
   The provider-bound fragment states the foreground app name and window title verbatim (lead line + `App: <app>` / `Title: <title>`); the context block leads and the saved recognition prompt follows. Focused role/subrole and pid remain diagnostics-only. The fragment is gated on a non-empty title (App line included only when an app name was captured); if the title is empty or the target is Nyvox, no context prompt is produced. (Updated from the original title-only design — see Open Questions — after live testing showed the app name adds useful, low-cost biasing.)

5. **Path-aware prompt delivery.**  
   Existing prompt assembly should combine the saved recognition prompt and optional title fragment only when the current path supports prompt fields. Batch/SSE use the multipart `prompt` field. Realtime `server-vad` uses transcription `prompt`. Realtime `continuous` and `ManualCommitLowDelay` keep prompt omitted and record `realtime-continuous-does-not-support-prompt`.

6. **Debug truth over polish.**  
   Developer diagnostics must show:
   - what was captured,
   - whether a prompt fragment was built,
   - whether the current path supports context prompts,
   - whether it was sent,
   - the exact title prompt text when sent,
   - the omission reason when not sent.

7. **Privacy boundary is part of the feature contract.**  
   Window titles can contain sensitive information, so context prompt sending is controlled by an explicit setting/default that can be disabled and must be covered by remote-recognition disclosure. Diagnostics can show the title in developer mode, but exported/copy diagnostics should make this content obvious and bounded.

## Risks / Trade-offs

- **Window titles may be sensitive** → keep capture limited to titles, expose a setting/diagnostic disclosure, and avoid richer text capture in this change.
- **Context capture can race with HUD/focus changes** → snapshot before HUD show/dispatch and mark `target-is-nyvox` if the adapter still sees a Nyvox window.
- **macOS Accessibility may be missing** → return L1 app/window data when possible and set focused-role status to `permission-missing`; dictation continues.
- **Windows focused-control metadata may be shallow without UI Automation** → first pass records hwnd title/process/class-style metadata and leaves full UIA role as a later enhancement.
- **Prompt support varies by realtime shape** → encode delivery decisions from the resolved path/shape and test that continuous/manual-low-delay never sends context prompt fields.
- **Adding context capture before recording could hurt onset latency** → keep the call bounded and synchronous only for cheap L1/L2; never block microphone startup on slow platform introspection.

## Migration Plan

1. Add the core DTOs and platform fallback.
2. Implement macOS and Windows L1 capture, then L2 best-effort focused role where cheap and permission-safe.
3. Snapshot context in `begin_recording` and attach it to local session diagnostics.
4. Add the active-title sharing setting/disclosure, then build and thread title-only context prompt fragments through batch/SSE and realtime `server-vad` when enabled.
5. Add diagnostics UI/copy output for capture and delivery details.
6. Add tests for title-only construction, prompt-compatible/incompatible paths, Nyvox-target omission, and privacy-safe diagnostic boundaries.

Rollback: disable prompt delivery and keep diagnostics-only context capture, or return unsupported context from the platform wrapper while leaving recognition behavior unchanged.

## Open Questions

- Should active-title sharing default on after explicit disclosure, or require the user to opt in manually?
- ~~Should app name ever be sent along with title, or remain diagnostics-only in the first release?~~ **Resolved: send the app name with the title** (verbatim `App: <app>` line), after live testing — it is cheap, factual context that helps recognition without inferring app category/tone. Focused role/subrole/pid remain diagnostics-only.
- Is lightweight Windows class/title metadata sufficient for L2, or should full UI Automation be part of this same change?
