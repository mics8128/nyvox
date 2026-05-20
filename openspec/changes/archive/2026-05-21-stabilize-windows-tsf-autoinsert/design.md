## Context

The archived TSF text service change established a Windows-only COM text service, registration helper, IPC handoff, edit-session transcript commit, and developer smoke tooling. App-level testing showed that the service, IPC, and focus lifecycle is too fragile for the current product path.

The remaining gap is cross-cutting: the Tauri app must drive final transcript text through `OutputMode::AutoInsert`, Windows must insert without clipboard mutation or visible input-method registration, and common target compatibility must be recorded with stable failure categories.

## Goals / Non-Goals

**Goals:**
- Verify the full Nyvox Windows app path from final transcript to native Unicode AutoInsert in a focused external target.
- Keep Windows AutoInsert clipboard-free unless the user explicitly selects clipboard-only output or invokes a recovery action.
- Remove active TSF runtime registration, diagnostics, and helper code so Win+Space/input-method state is unaffected by Nyvox.
- Record compatibility outcomes for common Windows targets using stable result categories.

**Non-Goals:**
- Adding IME composition UI, candidate UI, or language-specific IME behavior.
- Implementing a clipboard-based automatic fallback.
- Guaranteeing automated GUI compatibility coverage across every Windows app.
- Bypassing secure input, elevated target, desktop, policy, or target-specific input restrictions.
- Changing macOS insertion behavior.

## Decisions

1. Native `SendInput` Unicode events are the primary Windows path.

   Rationale: transcript text is Unicode, and the native event path avoids clipboard mutation, TSF registration, visible input-method entries, COM lifetime issues, and per-process TSF DLL loading behavior. Keeping TSF as an experimental secondary path would preserve the same cleanup and diagnostic surface that made the feature confusing.

2. Make app E2E validation the release gate.

   CLI or unit smoke tests do not prove the production recognition-to-insertion path. This change gates stabilization on a Nyvox app run that produces final text, uses `OutputMode::AutoInsert`, and inserts into a fresh focused external text target.

3. Verify TSF cleanup once before removing artifacts.

   Existing development TSF registration must be unregistered before the helper DLL and build artifacts are removed. Once cleanup verifies that COM/profile/CTF state is absent, the active app should not expose TSF diagnostics.

4. Use manual compatibility evidence with stable categories.

   Windows app targets vary in input handling and privilege boundaries. Compatibility documentation will record target, version when practical, result, failure category, and recovery guidance. Automated tests can support this, but manual user-run evidence is acceptable for targets that require interactive focus.

## Risks / Trade-offs

- Some applications reject injected Unicode input -> Preserve final text, return stable blocked/target-lost categories, and require explicit user action for clipboard recovery.
- Elevated or protected targets reject input -> Preserve final text and document same-integrity or explicit clipboard recovery.
- Clipboard mutation returns through fallback pressure -> Keep clipboard handoff behind explicit user action and verify diagnostics do not record implicit clipboard save/restore during AutoInsert.
- Agent-run GUI tests can produce misleading results -> Treat them as developer smoke evidence only; final compatibility entries may be user-run/manual.

## Migration Plan

1. Verify existing TSF registration is removed.
2. Wire the app AutoInsert flow to native Windows Unicode input events.
3. Refine diagnostics/failure mapping based on observed app path failures.
4. Remove TSF runtime/helper/docs from the active workspace surface.
5. Record the compatibility matrix and accepted limitations.
6. Re-run Windows workspace checks and OpenSpec validation; run macOS checks when a macOS environment is available to confirm target-gated code remains isolated.

Rollback is to keep the existing clipboard-only output mode available as the explicit user-selected recovery path.

## Open Questions

- Which additional target classes should be release-gating after Notepad, Chromium textarea, and VS Code?
