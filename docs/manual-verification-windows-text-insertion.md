# Windows Text Insertion Manual Verification Checklist

Use fresh target applications for every run. Windows AutoInsert uses native Unicode input injection.

## Baseline

- Confirm Windows AutoInsert uses the native input adapter path.
- Confirm Windows AutoInsert does not mutate clipboard diagnostics.
- Confirm final transcript text is preserved on insertion failure.

## Nyvox App E2E Smoke

Use this path for product validation.

1. Close and reopen the target app.
2. Open a fresh Notepad window and focus the editor.
3. Run Nyvox with output mode set to `auto-insert`.
4. Produce one final transcript through the normal voice-input flow.
5. Confirm the transcript appears in Notepad at the caret.
6. Open diagnostics and confirm clipboard diagnostics did not change.

Expected pass:

```text
status=Inserted
backend=sendinput-unicode
clipboard_diagnostics=snapshot/restores unchanged
```

The inserted transcript text may be any Unicode language.

## Targets

For each target:

- Focus a writable text field.
- Produce final text through Nyvox AutoInsert.
- Record `status`, stable error code if any, and elapsed time.
- Confirm inserted text appears at the caret if status is `Inserted`.
- Confirm final text is preserved when status is failed.

Targets to cover:

| Target | Path | Gate | Result | Category | Recovery |
| --- | --- | --- | --- | --- | --- |
| Notepad | App E2E | Release-gating | Pass by user test | supported | Restart target app and retry. |
| Edge or Chrome textarea | Manual target test | Release-gating | Pass by user test | supported | Retry with a focused writable textarea. |
| VS Code editor | Manual target test | Release-gating | Pass by user test | supported | Restart VS Code if input focus is stale. |
| Windows Terminal prompt or shell input | Manual target test | Documented limitation until proven | Pass by user test | supported | Use explicit clipboard handoff if target rejects injected Unicode input. |
| Office or Teams text field | Manual target test | Documented limitation until proven | Pass by user test across different applications | supported | Restart app and record unsupported targets if input is refused. |
| Secure input field, such as a password box | Manual failure test | Release-gating failure behavior | Expected fail | secure/protected | Do not insert; require explicit user recovery. |
| Elevated target while Nyvox is not elevated | Manual failure test | Release-gating failure behavior | Expected fail | elevated-blocked | Run same-integrity target or use explicit clipboard handoff. |

Release-gating pass cases are Notepad, Chromium textarea, and VS Code. Windows Terminal, Office, and Teams are documented limitations until manual evidence proves stable behavior. Failure-behavior gates must preserve final text and must not mutate the clipboard implicitly.

## User Verification

2026-05-21: User confirmed Windows AutoInsert now inputs normally and was tested across different applications.

## Expected Failure Handling

- Missing or unsupported target: `target-missing` or `target-lost`.
- Secure or protected target: `secure-protected`.
- Elevated target: `elevated-blocked` in the matrix and preserved final text in the app.
- Input injection blocked: `target-lost` or `input-injection-blocked`.
- No failure path should read, write, snapshot, or restore clipboard content unless the user explicitly invokes clipboard fallback.
