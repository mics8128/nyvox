## Context

The current onboarding flow, settings screens, and HUD layouts are fully functional but suffer from two main issues:
1. Copy wordiness: The user-facing text includes detailed implementation details, extra warnings, and tips that add cognitive load.
2. Rigid HUD architecture & large layout: The HUD window is hardcoded to a width of 400px, and its components (`Pill`, `RecoveryCard`) are rendered directly within the event-handling logic, making it difficult to swap designs.

## Goals / Non-Goals

**Goals:**
- Shrink the HUD size to be smaller, cleaner, and less intrusive (e.g., width 280px, compact height).
- Modularize the HUD UI by extracting the presentational layer into a replaceable theme interface.
- Provide a `MiniTheme` as the default active HUD layout.
- Simplify all Taiwanese/Chinese copy in the settings sections and onboarding wizard to be short and clear.

**Non-Goals:**
- Implementing a settings toggle to switch themes dynamically from the UI (theme swapping is done in code for modularity in this task; dynamic user selection is deferred to a future milestone).
- Modifying the core voice capture session state machine.

## Decisions

### 1. Separation of Logic and Presentation in HUD
Currently, `HudRoot.tsx` manages both the Tauri event listening/reduction and the direct rendering of the `Pill` and `RecoveryCard`. 
We will refactor this by defining a theme contract:
```typescript
export interface HudTheme {
  id: string;
  Pill: React.ComponentType<{
    view: HudView;
    onCancel: () => void;
  }>;
  RecoveryCard: React.ComponentType<{
    view: HudView;
    onCopy: () => void;
    onRetry: (text: string) => void;
    onClose: () => void;
  }>;
}
```
We will place themes inside a `ui/src/hud/themes/` directory. By default, `HudRoot` will render the active theme, which we will set to `MiniTheme`. This allows future developers to add custom themes (e.g., `CircleTheme`, `StatusBarTheme`) by simply implementing the interface and registering them.

### 2. Hardcoded HUD Width Reduction to 280px
To make the HUD "mini", we will update the hardcoded width from `400.0` to `280.0` across:
- `src-tauri/tauri.conf.json` (width: 280)
- `src-tauri/src/lib.rs` (change `400.0` dimensions to `280.0` in event handlers and resizing commands)
- `ui/src/hud/hud.css` (reduce `.hud-pill` and `.hud-recovery` max-width to 280px)

### 3. Copy Simplification in Onboarding and Settings
We will streamline all Taiwanese copy in `OnboardingWizard.tsx` and all files under `ui/src/settings/sections/` to use short, action-oriented instructions. Bullet points, explanations of future versions, and redundant hints will be removed.

## Risks / Trade-offs

- **[Risk]** Text truncation: A smaller 280px HUD might clip long partial transcripts or long error messages.
  - **[Mitigation]** We will ensure `text-overflow: ellipsis` is applied correctly. For error codes, we will display them cleanly.
- **[Risk]** Keyring/Keychain dependencies: Any UI change must not break the existing Keychain API key saving behavior.
  - **[Mitigation]** The simplification will only touch presentational text and headers; we will keep the form state bindings (`RecognitionForm`) intact.
