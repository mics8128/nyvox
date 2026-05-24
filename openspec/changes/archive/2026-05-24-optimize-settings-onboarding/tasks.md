## 1. Design System & Style Refinements

- [x] 1.1 Add glassmorphism CSS helper variables and layout rules in `ui/src/global.css`
- [x] 1.2 Update common UI primitives in `ui/src/settings/components.tsx` to add glass cards, micro-animations, and animated focus rings

## 2. Onboarding Wizard Redesign

- [x] 2.1 Refactor `ui/src/settings/OnboardingWizard.tsx` to use a floating glass card with an interactive, animated progress tracker
- [x] 2.2 Rebuild the welcome disclosure page with contrasting local privacy vs remote cloud columns and a polished consent check
- [x] 2.3 Redesign the permissions step into a cards grid containing description icons, real-time badges, and a custom relaunch notification banner
- [x] 2.4 Refine the onboarding hotkey step and test dictation layouts to match the new visual styling

## 3. Speech Recognition Form Simplification

- [x] 3.1 Refactor `ui/src/settings/RecognitionForm.tsx` to group advanced configurations under an expandable settings details accordion
- [x] 3.2 Simplify the default layout of the form to present an API-key-only happy path for standard users

## 4. Settings Shell Responsive Layout

- [x] 4.1 Update `ui/src/settings/SettingsShell.tsx` to implement a vertical sidebar layout on desktop viewports (>= 640px)
- [x] 4.2 Add mobile-responsive query to collapse the sidebar into a horizontal tab layout on small viewports
- [x] 4.3 Polish the search dropdown popover and sidebar transition hover states

## 5. Verification & Testing

- [x] 5.1 Run Vite dev check and verify theme variables work for light/dark modes
- [x] 5.2 Test full onboarding walkthrough and settings navigation to ensure accessibility and responsive design
