## Why

The onboarding flow and settings sections currently contain excessive wordiness and technical jargon, which increases cognitive load for new users. Additionally, the voice input HUD is larger than necessary and lacks modularity, making it difficult to maintain or replace with alternative visual designs (themes) in the future. 

## What Changes

- **Optimization of Onboarding Flow**: Simplify instructions, remove redundant explanations, and focus on clean, high-impact guidance.
- **Simplification of Settings Page**: Streamline descriptions in General, Recognition, Input, Output, Privacy, and Diagnostics sections.
- **HUD Optimization**: Redesign the HUD window visual layout to be smaller and more compact, reducing screen intrusion.
- **HUD Modularization**: Refactor the HUD code into a modular architecture (e.g., separating state logic from presentational rendering and establishing a theme/layout registry) to support future alternative visual designs.

## Capabilities

### New Capabilities
<!-- None -->

### Modified Capabilities
- `voice-input-hud-window`: The HUD window is redesigned to be smaller and more mini, and refactored to support replaceable visual layout/themes.
- `voice-input-ui`: The onboarding wizard steps and the settings panels are updated to use concise copy with only the necessary instructions.

## Impact

- `ui/src/settings/OnboardingWizard.tsx`: Content and layout simplified to make onboarding quicker.
- `ui/src/settings/sections/*`: Simplified explanatory text across all sections.
- `ui/src/hud/HudRoot.tsx`: Refactored to separate the core HUD logic/state management from the presentation, enabling swappable HUD visual components (themes).
- `ui/src/hud/hud.css`: Updated for a smaller, more mini HUD.
- `src-tauri/src/lib.rs`: Update HUD size constants (e.g., width from 400 to 280, default height from 96 to 48/64) to reflect the mini HUD size.
