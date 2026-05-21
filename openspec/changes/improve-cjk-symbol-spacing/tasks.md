## 1. Spacing engine (AutoCorrect)

- [ ] 1.1 Add the `autocorrect` dependency (MIT) to the workspace.
- [ ] 1.2 Confirm AutoCorrect's spacing rules can be enabled in isolation via its Rust API; enable `space-word`, `space-punctuation`, `space-bracket`, `space-dollar`, `no-space-fullwidth`.
- [ ] 1.3 Replace/augment `format_mixed_chinese_english` + `cleanup_punctuation_spacing` with the AutoCorrect-backed spacing pass so half-width symbols against CJK get a boundary space.

## 2. Settings and wiring

- [ ] 2.1 Add `auto_spacing` (bool), `punctuation_width` (Off / FullWidth), and `spellcheck` (bool) to settings with locale-derived defaults (auto_spacing on for zh-TW/zh-CN else off; punctuation_width Off; spellcheck off) and safe parsing of older files.
- [ ] 2.2 Apply the preferences in post-processing order: spoken-punctuation → script conversion → spacing → punctuation-width (full-width via AutoCorrect `fullwidth`) → optional spellcheck.
- [ ] 2.3 Keep wording faithful: no enabled rule may alter the user's words.

## 3. Settings UI

- [ ] 3.1 Add a grouped "Chinese text formatting" block in Output settings with Auto spacing (on/off), Punctuation width (leave-as-is / full-width), and Word correction (on/off), each with a one-line description.
- [ ] 3.2 Localize the controls and descriptions in all five UI languages.
- [ ] 3.3 Seed defaults from the active locale (auto_spacing on for Chinese, off otherwise; punctuation_width leave-as-is; word correction off).

## 4. Licensing gate

- [ ] 4.1 Add a `cargo-deny` license audit (allow permissive: MIT/Apache-2.0/BSD/ISC/Zlib; deny GPL/AGPL/LGPL) and run it on the locked dependency tree.

## 5. Tests and validation

- [ ] 5.1 Spacing: `82%用到27號` → `82% 用到 27 號`; `25°C高` → `25°C 高`; symbol stays attached to its number (`82%`).
- [ ] 5.2 English term inside Chinese sentence keeps the term and gets readable spacing.
- [ ] 5.3 Spoken punctuation mapping unchanged.
- [ ] 5.4 Punctuation width: Off leaves text untouched; Full-width converts `,` `.` `?` → `，` `。` `？` without changing wording.
- [ ] 5.5 Word correction: off leaves wording unchanged; on normalizes only known-term casing (github→GitHub).
- [ ] 5.6 Non-Chinese locale: formatting defaults off, text not reformatted.
- [ ] 5.7 Spike: measure AutoCorrect binary-size contribution; decide AutoCorrect vs porting the pangu spacing regex.
- [ ] 5.8 Run targeted Rust tests for post-processing.
- [ ] 5.9 Run `openspec validate improve-cjk-symbol-spacing --strict`.
