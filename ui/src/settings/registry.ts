import type { MessageKey } from "../i18n/en";

// The settings sections, in tab order. Diagnostics is an advanced, developer-mode
// only tab placed after the everyday tabs.
export type SectionId =
  | "general"
  | "recognition"
  | "input"
  | "output"
  | "privacy"
  | "diagnostics"
  | "about";

export type SectionMeta = {
  id: SectionId;
  labelKey: MessageKey;
  /** Only shown when developer mode is enabled. */
  devOnly?: boolean;
  /** Rendered as an advanced/secondary tab, visually separated. */
  advanced?: boolean;
};

// Everyday tabs first; Diagnostics (advanced, dev-only) sits before About.
export const SECTIONS: SectionMeta[] = [
  { id: "general", labelKey: "nav.general" },
  { id: "input", labelKey: "nav.input" },
  { id: "output", labelKey: "nav.output" },
  { id: "recognition", labelKey: "nav.recognition" },
  { id: "privacy", labelKey: "nav.privacy" },
  { id: "diagnostics", labelKey: "nav.diagnostics", devOnly: true, advanced: true },
  { id: "about", labelKey: "nav.about" },
];

// A single searchable setting. `labelKey` is the SAME localized key the section
// renders, so search terms + jump targets never drift from the visible label
// (decision 7). `focusTargetId` is an optional DOM id to focus after navigation.
export type SettingEntry = {
  section: SectionId;
  labelKey: MessageKey;
  devOnly?: boolean;
  focusTargetId?: string;
};

// Stable DOM ids assigned to the controls that search can focus.
export const FOCUS_IDS = {
  language: "set-language",
  theme: "set-theme",
  activationMode: "set-activation-mode",
  hotkeyBinding: "set-hotkey-binding",
  outputScript: "set-output-script",
  autoSpacing: "set-auto-spacing",
  punctuationWidth: "set-punctuation-width",
  titleSharing: "set-title-sharing",
  developerMode: "set-developer-mode",
} as const;

// The searchable settings registry. Keep entries pointing at real, visible
// labels; dev-only entries are filtered out before they can surface in search.
export const SETTINGS_REGISTRY: SettingEntry[] = [
  // General
  { section: "general", labelKey: "language.label", focusTargetId: FOCUS_IDS.language },
  { section: "general", labelKey: "theme.label", focusTargetId: FOCUS_IDS.theme },
  { section: "general", labelKey: "general.ready.label" },
  { section: "general", labelKey: "general.setup.label" },
  { section: "general", labelKey: "general.hotkey.title" },
  { section: "general", labelKey: "general.launch.label" },
  { section: "general", labelKey: "general.listening.label" },
  // Recognition (Provider)
  { section: "recognition", labelKey: "recform.provider" },
  { section: "recognition", labelKey: "recform.experience" },
  { section: "recognition", labelKey: "recform.prompts" },
  // Input
  {
    section: "input",
    labelKey: "input.activationMode.label",
    focusTargetId: FOCUS_IDS.activationMode,
  },
  { section: "input", labelKey: "input.binding.label", focusTargetId: FOCUS_IDS.hotkeyBinding },
  // Output
  { section: "output", labelKey: "output.script.label", focusTargetId: FOCUS_IDS.outputScript },
  { section: "output", labelKey: "output.spacing.label", focusTargetId: FOCUS_IDS.autoSpacing },
  {
    section: "output",
    labelKey: "output.punctuation.label",
    focusTargetId: FOCUS_IDS.punctuationWidth,
  },
  // Privacy
  { section: "privacy", labelKey: "privacy.disclosure.title" },
  { section: "privacy", labelKey: "privacy.retention.label" },
  {
    section: "privacy",
    labelKey: "privacy.titleSharing.label",
    focusTargetId: FOCUS_IDS.titleSharing,
  },
  // About
  { section: "about", labelKey: "about.version.label" },
  {
    section: "about",
    labelKey: "about.developer.label",
    focusTargetId: FOCUS_IDS.developerMode,
  },
  // Diagnostics (developer-only — never surfaced unless developer mode is on)
  { section: "diagnostics", labelKey: "diagnostics.section.title", devOnly: true },
];
