## Context

The Nyvox settings and onboarding flows are currently built with a top-navigation bar layout and simple card lists. The UI is functional but looks plain, and the setup steps (disclosure, API configuration, permissions, and hotkeys) are dense with technical fields. To elevate Nyvox to a premium utility app, we need a technical design that introduces a beautiful, glassmorphic layout system, stream-lines user interactions, and provides a polished vertical/horizontal responsive shell.

## Goals / Non-Goals

**Goals:**
- **Aesthetic Excellence**: Implement a glassmorphic visual style with `backdrop-filter`, thin borders, modern spacing, and subtle micro-animations.
- **Onboarding Simplification**: Hide technical options (custom endpoints, specific models, etc.) under an "Advanced" accordion during onboarding to present a clean, API-key-only happy path.
- **Visual Permissions Grid**: Present system permissions as a grid of styled cards with descriptive icons and real-time status badges.
- **Responsive Layout**: Upgrade `SettingsShell` to use a vertical sidebar layout on desktop sizes (>= 640px) that collapses into a scrollable horizontal tab bar on smaller widths.
- **Keyboard & Reduced Motion Usability**: Maintain full keyboard accessibility and disable layout animations for users who prefer reduced motion.

**Non-Goals:**
- **Backend/Rust Core Refactoring**: We will not change how permissions are requested, how hotkeys are validated in Rust, or how settings are stored. All Tauri APIs remain unchanged.
- **HUD Redesign**: Redesigning the voice session floating HUD itself is out of scope.

## Decisions

### 1. Unified Glassmorphism Design Tokens
We will expand the CSS tokens in `global.css` to support translucent glass surfaces, subtle hover effects, and modern shadow states:
- **Approach**: Leverage tailwind utility classes combined with custom styling in `settings.css`.
- **Implementation**:
  - Add translucent utility combinations like `bg-surface/80 backdrop-blur-md` for the wizard card and settings container.
  - Introduce custom border styles (e.g., `border-border/50`) to create soft, semi-transparent edges.
  - Utilize Outfit/Inter system font typography and modern gradients.

### 2. Streamlined Speech Setup (Advanced Toggle Accordion)
Currently, the onboarding speech setup step displays the full `RecognitionForm`, which lists endpoint base URLs, model selection, experience paths, and custom prompt boxes.
- **Approach**: Introduce a collapsible section for advanced settings.
- **Onboarding Experience**:
  - Display *only* the API Key input by default.
  - Underneath, add an "Advanced Settings" details/accordion block.
  - Toggling this block reveals Custom Endpoint, Experience Path, and Prompts fields.
  - Keep the reactive validation and model discovery active, showing a clear connection pill.

### 3. Permissions Grid Dashboard Component
Instead of a simple vertical list of permissions with plain buttons, we will build a card grid:
- **Card layout**: A grid of `1fr 1fr 1fr` on wide viewports (collapsing to `1fr` on small viewports).
- **Styling**:
  - Each card represents one permission (Microphone, Accessibility, Input Monitoring).
  - Cards feature a decorative circular background, a status badge (e.g., green "Ready" vs orange "Needs Action"), description of *why* it's needed, and a styled button to trigger system prompts.
  - Dynamic relaunch card: A beautiful banner at the bottom that appears with a fade-in animation if Accessibility is granted but requires relaunch.

### 4. Responsive Sidebar Layout in SettingsShell
To fit macOS styling guidelines, Nyvox Settings should look like a native sidebar application rather than a top-tab browser page.
- **Desktop/Tablet Layout (>= 640px)**:
  - Sidebar on the left (width: 240px) showing vertical tab buttons.
  - Content pane on the right showing the active section.
  - Sticky header at the top of the content pane containing the search field.
- **Mobile Layout (< 640px)**:
  - Collapse sidebar into a horizontal scrollable tab bar (keeping backward compatibility with existing top-tab behavior).

## Risks / Trade-offs

- **[Risk] High-blur overhead on older CPUs** → Use GPU-accelerated standard transitions and fallback to solid colors if `backdrop-filter` is unsupported or performance is constrained.
- **[Risk] Reduced Motion accessibility** → Implement a media query listener `@media (prefers-reduced-motion)` to turn off all slide-in or pulsing animations.
