## 1. Copy Optimization (Onboarding & Settings)

- [x] 1.1 Streamline Taiwanese copy in `ui/src/settings/OnboardingWizard.tsx` to make onboarding steps (Disclosure, Recognition, Permissions, Hotkey, and Test step) concise and action-oriented.
- [x] 1.2 Simplify description text and remove redundant hints in `ui/src/settings/sections/` files (General, Recognition, Input, Output, Privacy, Diagnostics, and About sections).

## 2. HUD Modularization

- [x] 2.1 Create the theme type definition file at `ui/src/hud/themes/types.ts` defining the swappable HUD visual layout component contract.
- [x] 2.2 Create `ui/src/hud/themes/MiniTheme.tsx` containing the presentational layout code for the Pill and RecoveryCard.
- [x] 2.3 Refactor `ui/src/hud/HudRoot.tsx` to separate logic (Tauri event listeners, state reduction) from representation by loading and rendering the active HUD theme layout.

## 3. HUD Sizing Optimization

- [x] 3.1 Modify `src-tauri/tauri.conf.json` to decrease HUD webview window default width from `400` to `280`.
- [x] 3.2 Update Rust window width constraints and set-size calls from `400.0` to `280.0` inside `src-tauri/src/lib.rs`.
- [x] 3.3 Adjust styling classes in `ui/src/hud/hud.css` to fit a 280px-wide boundary, making font sizes, wave bars, the loading spinner, cancel button, and padding more compact.

## 4. Verification and Testing

- [x] 4.1 Launch local development server using `pnpm dev` and manually verify that settings and onboarding steps render correctly without console errors.
- [x] 4.2 Run the HUD visual test suite (using debug fixture `hud.html?debug=1`) to confirm all HUD states (recording, transcribing, success, and recovery card) render correctly in the new mini dimensions.
