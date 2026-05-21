## 1. Conversion engine

- [ ] 1.1 Add the `ferrous-opencc` dependency (pinned version) to the workspace.
- [ ] 1.2 Add a converter module exposing faithful `s2t` (Traditional) and `t2s` (Simplified) conversion, built once per direction via a process-level `OnceLock`.
- [ ] 1.3 Remove the 15-character `simplified_to_traditional` table.

## 2. Post-processing wiring

- [ ] 2.1 Add an `output_script` preference (Off / Traditional / Simplified) to settings with a locale-derived default and safe parsing of settings files that lack the field.
- [ ] 2.2 Route post-processing through the converter selected by `output_script`, applied to both partial and final text across the realtime, batch, and SSE paths.
- [ ] 2.3 Ensure the per-call post-processor at `src-tauri/src/capture.rs:991` does not reload dictionaries (use the shared singleton).
- [ ] 2.4 Leave non-Han text (English, digits, punctuation, Japanese kana, Hangul) untouched; Off performs no conversion.

## 3. Settings UI

- [ ] 3.1 Add an Output script control (Off / Traditional / Simplified) in the Output section, each option with a one-line description of its effect.
- [ ] 3.2 Localize the control and option descriptions in all five UI languages.
- [ ] 3.3 Default the control from the active locale (zh-TW→Traditional, zh-CN→Simplified, otherwise Off).

## 4. Tests and validation

- [ ] 4.1 Disambiguation tests: `头发`→`頭髮`, `发现`→`發現`.
- [ ] 4.2 Faithfulness tests (Traditional mode): `軟件` stays `軟件`, `視頻` stays `視頻` — never `軟體` / `影片`.
- [ ] 4.3 Simplified-leak normalization (Traditional mode): `这个`→`這個`, `软件`→`軟件`.
- [ ] 4.4 Simplified direction: `這個`→`这个` with no vocabulary substitution.
- [ ] 4.5 Non-Han and Japanese-kanji-when-Off untouched; Off passes text through unchanged.
- [ ] 4.6 Partial/final script consistency within a session.
- [ ] 4.7 Spike: confirm `s2t` faithfulness/disambiguation on a representative sample and measure binary-size growth.
- [ ] 4.8 Run targeted Rust tests for post-processing.
- [ ] 4.9 Run `openspec validate add-output-script-conversion --strict`.
