## Why

The mixed Chinese/English spacing in `format_mixed_chinese_english` (`crates/nyvox-core/src/post_processing/mod.rs`) only inserts a space between CJK and ASCII **alphanumeric** characters (`needs_space_between` → `is_ascii_word` = `is_ascii_alphanumeric`). Half-width **symbols** attached to a number are not covered, so real dictation output looks wrong:

```
82%用到27號   →   82%用到 27 號     (no space between % and 用)   ← bug
```

This is one instance of a class: any half-width symbol sitting against a CJK character (`%`, `°`, `$`, brackets …) is missed. The fix is to complete the CJK↔half-width spacing rule.

Dictation lands in casual prose contexts — chat, AI prompts, the occasional email — not code or Markdown, so the usual "don't run paranoid spacing on markup" caveat does not apply. The maintained, pure-Rust **AutoCorrect** crate (MIT) implements exactly this CJK↔half-width spacing (the "pangu / 盤古之白" rule set) and is a good fit.

These behaviors — spacing, punctuation width, and word-casing correction — are **Chinese typographic conventions**, not universal CJK ones. Japanese has no strong convention for Japanese↔Latin spacing and uses different punctuation (。、); Korean already word-spaces and is not even a Nyvox UI language. So the formatting features default **on for Chinese locales and off for everyone else** (ja/ko/en/es), and each is a user-overridable setting. They also stay **faithful**: they change only spacing, punctuation form, and known-term casing — never the user's wording (consistent with `add-output-script-conversion`).

## What Changes

- Complete the CJK↔half-width spacing so half-width symbols against CJK get a boundary space (`82%用到` → `82% 用到`), while symbols stay attached to their number (`82%`). Adopt AutoCorrect's spacing rules.
- Use AutoCorrect with **only spacing rules enabled** by default: `space-word`, `space-punctuation`, `space-bracket`, `space-dollar`, and `no-space-fullwidth` (also removes the stray space some output has after a full-width period). Punctuation-width and spellcheck are driven by the new settings below, not on by default.
- Add three Output settings, grouped as Chinese text formatting, with locale-derived defaults:
  - **Auto spacing** (CJK↔half-width spacing, fixes the `%` bug): On / Off. Default On for zh-TW/zh-CN, Off otherwise.
  - **Punctuation width**: Off (leave as-is) / Full-width (convert all to full-width). Default Off (all locales, faithful). Full-width uses AutoCorrect's `fullwidth` rule. A half-width direction is intentionally **not** offered — AutoCorrect has no force-all-to-half in Chinese, and per scope we do not build a custom map.
  - **Word correction (spellcheck)**: On / Off. Default Off (all locales, faithful). When On, AutoCorrect normalizes known-term casing (e.g. github→GitHub) without changing other words.
- Preserve the existing spoken-punctuation mapping (逗號→，, comma→, …) and the user's word choice.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `text-post-processing`: complete CJK↔half-width spacing to cover half-width symbols (fixing the `%` bug) via AutoCorrect's spacing rules, and add configurable, faithful, locale-defaulted punctuation-width and word-casing normalization that never alters wording.
- `voice-input-settings-shell`: add user-facing Chinese-text-formatting controls (Auto spacing, Punctuation width, Word correction) with per-option descriptions and locale-derived defaults.
- `voice-input-settings-diagnostics`: persist the three formatting preferences with safe defaults and migration for older settings files.

## Impact

- Sequencing: this change builds on `add-output-script-conversion`; both touch `crates/nyvox-core/src/post_processing/mod.rs` and the `Voice input settings` enumeration. Apply/archive `add-output-script-conversion` first, or reconcile the shared `Voice input settings` requirement at archive time.
- `crates/nyvox-core/src/post_processing/mod.rs`: replace/augment `format_mixed_chinese_english` + `cleanup_punctuation_spacing` with an AutoCorrect-backed spacing pass (spacing rules only); add punctuation-width and optional spellcheck steps driven by the new preferences; keep `apply_spoken_punctuation`, vocabulary, and whitespace steps. Order: spoken-punctuation → script conversion (other change) → spacing → punctuation-width → optional spellcheck.
- `crates/nyvox-core/src/settings`: add `auto_spacing` (bool), `punctuation_width` (Off / FullWidth), and `spellcheck` (bool) fields with locale-derived defaults and safe parsing of older files.
- `ui` (Output settings + `ui/src/i18n`): a grouped "Chinese text formatting" block with the three controls and one-line descriptions, localized in all five UI languages.
- `Cargo.toml`: add `autocorrect` (MIT), configured per the preferences.
- Tooling: add a `cargo-deny` license audit (allow permissive, deny GPL/AGPL/LGPL) as a pre-ship gate, since the product may be closed-source commercial.
- Tests (using real dictation samples): `82%用到27號` → `82% 用到 27 號`; `25°C高` → `25°C 高`; English term spacing preserved; spoken punctuation unchanged; punctuation-width Off untouched / Full converts ,.? → ，。？; spellcheck off leaves wording unchanged; non-Chinese locale leaves text unspaced by default; wording never changed.
- Non-goals: deciding/inserting punctuation from pauses or prosody (recognition model's or a future LLM-cleanup's job — AutoCorrect does not judge 句號 vs 逗號); imposing Chinese spacing/punctuation on Japanese/Korean by default; running spacing on code/Markdown markup; fixing recognition mishearings (e.g. 語音→四云); Korean-specific support (not a Nyvox UI language).
