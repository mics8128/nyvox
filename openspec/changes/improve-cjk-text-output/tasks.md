## 1. Script conversion (OpenCC)

- [ ] 1.1 Add `ferrous-opencc` (pinned) to the workspace.
- [ ] 1.2 Add a converter exposing faithful `s2t` (Traditional) and `t2s` (Simplified), built once per direction via a process-level `OnceLock`.
- [ ] 1.3 Remove the 15-character `simplified_to_traditional` table.

## 2. Spacing (AutoCorrect)

- [ ] 2.1 Add `autocorrect` (MIT); confirm spacing rules can be enabled in isolation via its Rust API.
- [ ] 2.2 Enable spacing rules only (`space-word`, `space-punctuation`, `space-bracket`, `space-dollar`, `no-space-fullwidth`).
- [ ] 2.3 Replace/augment `format_mixed_chinese_english` + `cleanup_punctuation_spacing` so half-width symbols against CJK get a boundary space.

## 3. Settings

- [ ] 3.1 Add `output_script` (Off / Traditional / Simplified), `auto_spacing` (bool), `punctuation_width` (Off / FullWidth), `spellcheck` (bool) with locale-derived defaults (zh-TW→Traditional/on, zh-CN→Simplified/on, otherwise Off/off; punctuation_width Off; spellcheck off) and safe parsing of older files. Resolve a `system` locale sentinel to a concrete locale before deriving defaults (Off/off when not Chinese).
- [ ] 3.2 Extend `TextProfile` to carry the output-script and formatting preferences into the processor; account for the hand-rolled settings serialization (struct + JSON write + JSON parse + runtime conversion).

## 4. Post-processing wiring

- [ ] 4.1 Apply steps in order: whitespace-normalize → vocabulary → spoken-punctuation → script conversion → spacing → punctuation-width (full-width via AutoCorrect `fullwidth`) → optional spellcheck, on the final inserted transcript (final-only), across realtime/batch/SSE.
- [ ] 4.2 Ensure the per-call processor in `handle_final_text` (`src-tauri/src/capture.rs`, ~line 1099) does not reload dictionaries (use the shared singletons).
- [ ] 4.3 Leave non-Han text (English, digits, punctuation, Japanese kana, Hangul) untouched; never alter the user's wording.

## 5. Settings UI

- [ ] 5.1 Add an Output script control (Off / Traditional / Simplified) and a grouped "Chinese text formatting" block (Auto spacing, Punctuation width, Word correction) in Output settings, each option with a one-line description.
- [ ] 5.2 Localize controls and descriptions in all five UI languages.
- [ ] 5.3 Seed defaults from the active locale.

## 6. Licensing gate

- [ ] 6.1 Add a `cargo-deny` license audit (allow MIT/Apache-2.0/BSD/ISC/Zlib; deny GPL/AGPL/LGPL) and run it on the locked dependency tree.

## 7. Tests and validation

- [ ] 7.1 Faithfulness: 軟件 stays 軟件, 視頻 stays 視頻 (never →軟體/影片) in Traditional mode.
- [ ] 7.2 Disambiguation: 头发→頭髮, 发现→發現.
- [ ] 7.3 Simplified-leak normalization: 这个→這個, 软件→軟件.
- [ ] 7.4 Simplified direction: 這個→这个 with no vocabulary substitution.
- [ ] 7.5 Spacing: `82%用到27號`→`82% 用到 27 號`; `25°C高`→`25°C 高`; symbol stays attached to its number. Combined conversion+spacing in one transcript: `这个用了82%` (Traditional mode) → `這個用了 82%`.
- [ ] 7.6 Punctuation width: Off untouched; Full converts `,` `.` `?` → `，` `。` `？` without changing wording.
- [ ] 7.7 Word correction: off leaves wording unchanged; on normalizes only known-term casing (github→GitHub).
- [ ] 7.8 Non-Han + Japanese-kanji-when-Off untouched; non-Chinese locale unspaced by default.
- [ ] 7.9 Final-only: the final inserted transcript carries conversion + spacing; the live partial preview is shown raw and replaced by the formatted final in one update.
- [ ] 7.10 Spike: confirm `s2t` faithfulness; measure combined binary growth against an acceptance threshold (reconsider AutoCorrect if > ~3–4 MB); confirm AutoCorrect Rust rule config.
- [ ] 7.11 Run targeted Rust tests for post-processing.
- [ ] 7.12 Run `openspec validate improve-cjk-text-output --strict`.
