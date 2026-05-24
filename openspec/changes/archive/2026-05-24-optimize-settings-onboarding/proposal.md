## Why

The current settings and onboarding flow in Nyvox, while functional, is visually basic and lacks the polished feel expected of a premium, modern desktop utility. Onboarding is a user's first touchpoint with Nyvox, and system permissions setup, API key entry, and hotkey recording can feel technical and intimidating.

By redesigning this flow to prioritize premium aesthetics (such as modern typography, curated color palettes, glassmorphism, responsive navigation, and smooth micro-animations) and optimizing the interactive steps, we can dramatically lower friction, build user trust regarding privacy, and deliver a "wow" first impression.

## What Changes

- **Visual Overhaul**: Rewrite the styling for settings and onboarding using a glassmorphic design system (`backdrop-blur`), subtle borders, consistent typography, smooth micro-animations, and harmonized dark/light themes.
- **Onboarding Layout Redesign**: Replace the step-by-step onboarding cards with a unified, floating wizard layout. Steps are presented via an interactive progress tracker with smooth transition animations.
- **Trust-building Disclosure**: Redesign the privacy disclosure screen into a readable, clear card layout that contrasts what is processed locally (audio activation, keychain storage) versus what is sent to the cloud.
- **Streamlined API & Recognition Setup**: Simplify the OpenAI/Custom endpoint setup. Hide advanced settings (like custom endpoints, prompts, and experience paths) under intuitive toggles, allowing standard OpenAI users to get started by entering only their API key.
- **Permissions Dashboard**: Upgrade the permissions step to a visual grid dashboard. Each permission (Microphone, Accessibility, Input Monitoring) is housed in a dedicated card with clear instructions, an illustrative icon, real-time status badges, and action buttons.
- **Responsive Settings Shell**: Redesign the settings navigation from a top bar to a sleek left sidebar on desktop/tablet viewports, and a compact bottom bar or drawer on mobile, optimizing layout efficiency.

## Capabilities

### New Capabilities
<!-- None needed, this is a pure UX/UI redesign of the existing settings shell and onboarding capability. -->

### Modified Capabilities
- `voice-input-settings-shell`: Refine onboarding and settings presentation requirements to incorporate simplified setup tracks, visual permission dashboards, and responsive layout guidelines.

## Impact

- **UI Components**: Modifications to `ui/src/settings/OnboardingWizard.tsx`, `ui/src/settings/SettingsShell.tsx`, `ui/src/settings/components.tsx`, `ui/src/settings/settings.css`, and section components.
- **L10n**: Add/refine localization strings in `ui/src/i18n/` to support the new descriptive UI text.
- **Performance**: High visual fidelity styling needs to remain responsive and lightweight, respecting `prefers-reduced-motion`.
