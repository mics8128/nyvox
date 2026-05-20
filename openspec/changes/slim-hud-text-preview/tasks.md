## 1. Pill component (MiniTheme.tsx)

- [ ] 1.1 Compute the displayed text (`view.finalText` on success, otherwise `view.partial`) and a faint state hint used only when there is no text yet
- [ ] 1.2 Add a text container ref; in an effect on `[text, isFinal]` set `scrollLeft = scrollWidth` while streaming and `0` on success, and toggle an `is-clip` class when `scrollWidth > clientWidth`
- [ ] 1.3 Remove the prominent state-label line and the endpoint-host line from the pill render
- [ ] 1.4 Make the left indicator adaptive: compact waveform when `levels` has audio energy, spinner while finalizing/inserting, dot on terminal states
- [ ] 1.5 Keep the cancel affordance only during active capture (recording / tail-finalizing / recognizing)

## 2. Styles (hud.css)

- [ ] 2.1 Restyle `.hud-pill` to a slim single-row layout; remove `.hud-host`
- [ ] 2.2 Add `.hud-preview` (text-first, `nowrap`, `overflow-x: hidden`) and `.hud-preview.is-clip` leading-edge `mask-image` fade
- [ ] 2.3 Compact the waveform so it fits the single-line indicator slot

## 3. Window sizing (src-tauri/src/lib.rs)

- [ ] 3.1 Reduce `HUD_DEFAULT_HEIGHT` to match the slimmer single-line pill (recovery height unchanged)

## 4. Verify

- [ ] 4.1 Run the dev fixture (`hud.html?debug=1`) and confirm: text is the hero, newest words stay visible on overflow, no host/label chrome, success shows full final text, recovery card unchanged
- [ ] 4.2 `pnpm --dir ui build` (or workspace build) passes with no type/lint errors
