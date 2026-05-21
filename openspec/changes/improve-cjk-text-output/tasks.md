## 0. Spike (done during apply)

- [x] 0.1 Measure binary: baseline 0.33 MB; +ferrous-opencc 2.54 MB (+2.2 MB, keep); +autocorrect crate 4.16 MB (+1.62 MB, mostly dead parser code — reject).
- [x] 0.2 Confirm `ferrous-opencc` lean default features (`s2t-conversion` + `t2s-conversion` only) and that `regex v1.12.3` is already in the dependency tree via tauri.
- [x] 0.3 Decision: use `ferrous-opencc` for conversion; port AutoCorrect's spacing/punctuation rules with the already-present `regex`; do not depend on `autocorrect`; drop spellcheck.

## 1. Script conversion (OpenCC)

- [ ] 1.1 Add `ferrous-opencc` (pinned) to `nyvox-core`.
- [ ] 1.2 Add a converter exposing faithful `s2t` (Traditional) and `t2s` (Simplified), built once per direction via a process-level `OnceLock`.
- [ ] 1.3 Remove the 15-character `simplified_to_traditional` table.

## 2. Spacing & punctuation (ported AutoCorrect rules)

- [ ] 2.1 Add `regex` to `nyvox-core` (already in the workspace tree via tauri). Do not add `autocorrect`.
- [ ] 2.2 Port AutoCorrect's spacing rules (MIT — attribute Jason Lee in source) with OnceLock-compiled regexes: WORD strategeries (CJK↔letters/digits incl. `[0-9][%]`→space, ±numbers, +/#, with the `%`/`$`/`\` code-prefix guard), the bracket rule, and the no-space-fullwidth cleanup. Skip backtick/dollar/dash. Use the AutoCorrect CJK class (`\p{Han}|\p{Hangul}|\p{Katakana}|\p{Hiragana}|\p{Bopomofo}`).
- [ ] 2.3 Port AutoCorrect's `fullwidth.rs` for the Punctuation width = Full option: convert `, . : ! ?` to full-width only in CJK context (`\p{CJ}`), skip `;`, avoid URLs/decimals.
- [ ] 2.4 Replace `format_mixed_chinese_english` + `cleanup_punctuation_spacing` with the ported rules.

## 3. Settings

- [ ] 3.1 Add `output_script` (Off / Traditional / Simplified), `auto_spacing` (bool), `punctuation_width` (Off / FullWidth) with locale-derived defaults (zh-TW→Traditional/on, zh-CN→Simplified/on, otherwise Off/off; punctuation_width Off) and safe parsing of older files. Resolve a `system` locale sentinel to a concrete locale before deriving defaults (Off/off when not Chinese).
- [ ] 3.2 Extend `TextProfile` to carry these preferences into the processor; account for the hand-rolled settings serialization (struct + JSON write + JSON parse + runtime conversion).

## 4. Post-processing wiring

- [ ] 4.1 Apply steps in order: whitespace-normalize → vocabulary → spoken-punctuation → script conversion → spacing → punctuation-width (Full only), on the final inserted transcript (final-only), across realtime/batch/SSE.
- [ ] 4.2 Ensure the per-call processor in `handle_final_text` (`src-tauri/src/capture.rs`, ~line 1099) does not rebuild dictionaries/regexes (use the shared singletons).
- [ ] 4.3 Leave non-Han text (English, digits, punctuation, Japanese kana, Hangul) untouched; never alter the user's wording.

## 5. Settings UI

- [ ] 5.1 Add an Output script control (Off / Traditional / Simplified) and a grouped "Chinese text formatting" block (Auto spacing on/off, Punctuation width leave-as-is/full-width) in Output settings, each with a one-line description.
- [ ] 5.2 Localize controls and descriptions in all five UI languages.
- [ ] 5.3 Seed defaults from the resolved active locale.

## 6. Licensing gate

- [ ] 6.1 Add a `cargo-deny` license audit (allow MIT/Apache-2.0/BSD/ISC/Zlib; deny GPL/AGPL/LGPL) and run it on the locked dependency tree.

## 7. Tests and validation

- [ ] 7.1 Faithfulness: 軟件 stays 軟件, 視頻 stays 視頻 (never →軟體/影片) in Traditional mode.
- [ ] 7.2 Disambiguation: 头发→頭髮, 发现→發現.
- [ ] 7.3 Simplified-leak normalization: 这个→這個, 软件→軟件; Simplified direction 這個→这个 with no vocabulary substitution.
- [ ] 7.4 Spacing: `82%用到27號`→`82% 用到 27 號`; symbol stays attached to its number; code-prefix `%s` / `$1` not spaced; `C++中文`→`C++ 中文`.
- [ ] 7.5 Combined conversion+spacing in one transcript: `这个用了82%` (Traditional mode) → `這個用了 82%`.
- [ ] 7.6 Punctuation width: Off untouched; Full converts `, . ! ?` → full-width in CJK context, skips `;`, leaves `Backbone.js` and `3.14` and URLs intact.
- [ ] 7.7 Non-Han + Japanese-kanji-when-Off untouched; non-Chinese locale unspaced by default.
- [ ] 7.8 Final-only: the final inserted transcript carries conversion + spacing; the partial preview is shown raw and replaced by the formatted final in one update.
- [ ] 7.9 Run targeted Rust tests for post-processing.
- [ ] 7.10 Confirm `regex` is linked into the final release binary (measure real app delta); confirm `t2s` on mixed input.
- [ ] 7.11 Run `openspec validate improve-cjk-text-output --strict`.
