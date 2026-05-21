# Windows Native Text Insertion

Nyvox Windows AutoInsert uses native Windows input injection as the primary runtime path. It sends UTF-16 text with `SendInput` and `KEYEVENTF_UNICODE`, matching the same broad strategy AutoHotkey documents for text-mode fallback.

This path does not require TSF registration and does not read, write, snapshot, restore, or paste through the clipboard.

Readiness diagnostics can confirm that a foreground window exists for an insertion attempt. They cannot prove that the focused control will accept injected Unicode input; compatibility is proven by a successful insertion attempt and failures preserve the final transcript for recovery.

## Behavior

- Regular Unicode text is sent as UTF-16 code units through `KEYEVENTF_UNICODE` key-down/key-up pairs.
- `\r`, `\n`, and `\r\n` are normalized to Enter.
- `\t` is sent as Tab.
- Backspace is sent as Backspace.
- Long input is chunked before the Windows `SendInput` practical batch limit.

## Expected Limitations

- Elevated targets may reject input from a non-elevated Nyvox process because of Windows integrity-level restrictions.
- Secure fields, protected desktops, UAC prompts, and some remote/terminal surfaces may reject injected input.
- Some applications treat Unicode injection as text messages rather than physical key presses, so shortcuts and hotstrings are not expected to trigger.

## Fallbacks

If native injection fails, Nyvox preserves final transcript text and requires explicit user action before clipboard handoff. Clipboard-only output remains available as an intentional mode.
