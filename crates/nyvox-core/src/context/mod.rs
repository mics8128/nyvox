//! Active application context: a best-effort, privacy-bounded snapshot of the
//! foreground app/window captured once at recording start, plus the title-only
//! provider prompt fragment derived from it.
//!
//! Boundary (enforced by construction — there are no fields for richer data):
//! the snapshot holds only L1/L2 metadata (app identity, pid, window title,
//! focused role/subrole). It NEVER carries page contents, selected text,
//! cursor-near text, document snippets, clipboard contents, URLs queried from
//! separate APIs, raw audio, or transcript text. A window title may itself
//! contain sensitive strings; it is treated as bounded active context governed
//! by the active-title sharing setting.

/// Lead line for the one provider-bound context fragment this feature produces.
/// Deliberately a plain statement of fact — no app classification, task
/// inference, or writing guidance; the app name and title are stated verbatim.
pub const CONTEXT_LEAD_LINE: &str = "User is currently using voice input in:";

/// Why an active application context snapshot is not fully available. Stable
/// codes surfaced in developer diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextFallbackReason {
    /// The platform has no active-context adapter (unsupported-platform wrapper).
    UnsupportedPlatform,
    /// No foreground target exists (e.g. no focused app/window).
    NoForegroundTarget,
    /// A required OS permission (e.g. macOS Accessibility) is missing.
    PermissionMissing,
    /// The foreground target is a Nyvox-owned window.
    TargetIsNyvox,
    /// The platform adapter attempted capture but failed.
    CaptureFailed,
}

impl ContextFallbackReason {
    /// Stable, privacy-safe code for diagnostics.
    pub fn code(self) -> &'static str {
        match self {
            ContextFallbackReason::UnsupportedPlatform => "unsupported-platform",
            ContextFallbackReason::NoForegroundTarget => "no-foreground-target",
            ContextFallbackReason::PermissionMissing => "permission-missing",
            ContextFallbackReason::TargetIsNyvox => "target-is-nyvox",
            ContextFallbackReason::CaptureFailed => "capture-failed",
        }
    }
}

/// Overall capture status for the snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextCaptureStatus {
    /// L1 (and possibly L2) metadata was captured.
    Captured,
    /// No usable context was captured; see the fallback reason.
    Unavailable,
}

impl ContextCaptureStatus {
    pub fn code(self) -> &'static str {
        match self {
            ContextCaptureStatus::Captured => "captured",
            ContextCaptureStatus::Unavailable => "unavailable",
        }
    }
}

/// L2 focused-element metadata. Role/subrole only — never the element value or
/// surrounding document content.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FocusedElementContext {
    pub role: Option<String>,
    pub subrole: Option<String>,
}

impl FocusedElementContext {
    pub fn is_empty(&self) -> bool {
        self.role.is_none() && self.subrole.is_none()
    }
}

/// Best-effort foreground application/window snapshot. Bounded to L1/L2 metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveApplicationContext {
    /// Platform tag, e.g. "macos" / "windows" / "unsupported".
    pub platform: String,
    /// Human-readable foreground application name when available.
    pub app_name: Option<String>,
    /// Bundle identifier (macOS) or executable identity (Windows) when available.
    pub app_identity: Option<String>,
    /// Foreground process id when available.
    pub pid: Option<u32>,
    /// Foreground window title. May contain sensitive strings; governed by the
    /// active-title sharing setting before any provider send.
    pub current_title: Option<String>,
    /// L2 focused element role/subrole when available without reading content.
    pub focused: FocusedElementContext,
    /// Overall capture status.
    pub status: ContextCaptureStatus,
    /// Stable reason when the snapshot is unavailable/degraded.
    pub fallback_reason: Option<ContextFallbackReason>,
    /// True when the foreground target is a Nyvox-owned window. No provider-bound
    /// context prompt is built for such sessions.
    pub target_is_nyvox: bool,
}

impl ActiveApplicationContext {
    /// An unavailable snapshot with a stable fallback reason. Dictation proceeds.
    pub fn unavailable(platform: impl Into<String>, reason: ContextFallbackReason) -> Self {
        Self {
            platform: platform.into(),
            app_name: None,
            app_identity: None,
            pid: None,
            current_title: None,
            focused: FocusedElementContext::default(),
            status: ContextCaptureStatus::Unavailable,
            fallback_reason: Some(reason),
            target_is_nyvox: matches!(reason, ContextFallbackReason::TargetIsNyvox),
        }
    }

    /// The unsupported-platform fallback used by the cross-platform wrapper.
    pub fn unsupported() -> Self {
        Self::unavailable("unsupported", ContextFallbackReason::UnsupportedPlatform)
    }

    /// A snapshot whose foreground target is a Nyvox-owned window. No provider
    /// prompt is built from it.
    pub fn nyvox_target(platform: impl Into<String>) -> Self {
        let mut ctx = Self::unavailable(platform, ContextFallbackReason::TargetIsNyvox);
        ctx.target_is_nyvox = true;
        ctx
    }

    /// Build the neutral context prompt fragment (app name + window title), or
    /// `None` when there is no usable title or the target is Nyvox. It states the
    /// foreground app and title verbatim and adds no classification, task
    /// inference, or writing instructions. The active-title sharing setting is
    /// enforced separately by the caller (see [`context_prompt_if_shared`]).
    ///
    /// Both fields are sanitized before sending (the captured `current_title`
    /// stays raw for faithful diagnostics): invisible control / bidi-format
    /// characters — which apps like Telegram wrap names in (U+200E, U+2068/U+2069
    /// …) — are stripped so they never leak into the provider prompt. The fragment
    /// is gated on a non-empty title; the App line is included only when an app
    /// name was captured.
    pub fn context_prompt_fragment(&self) -> Option<String> {
        if self.target_is_nyvox {
            return None;
        }
        let title = sanitize_title(self.current_title.as_deref()?);
        if title.is_empty() {
            return None;
        }
        let mut block = String::from(CONTEXT_LEAD_LINE);
        if let Some(app) = self
            .app_name
            .as_deref()
            .map(sanitize_title)
            .filter(|s| !s.is_empty())
        {
            block.push_str(&format!("\nApp: {app}"));
        }
        block.push_str(&format!("\nTitle: {title}"));
        Some(block)
    }

    /// Context fragment gated by the active-title sharing setting: returns `None`
    /// when sharing is disabled even if a title exists.
    pub fn context_prompt_if_shared(&self, sharing_enabled: bool) -> Option<String> {
        if !sharing_enabled {
            return None;
        }
        self.context_prompt_fragment()
    }
}

/// True for characters stripped from a title before it is sent to a provider:
/// ASCII/Unicode control characters and invisible bidi/format characters that
/// some apps (e.g. Telegram) wrap names in. They add no recognition value and
/// would otherwise leak into the prompt.
fn is_stripped_invisible(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{200B}'..='\u{200F}'   // ZWSP/ZWNJ/ZWJ, LRM, RLM
            | '\u{202A}'..='\u{202E}' // bidi embeddings / overrides
            | '\u{2060}'..='\u{2064}' // word joiner, invisible operators
            | '\u{2066}'..='\u{2069}' // bidi isolates (LRI/RLI/FSI/PDI)
            | '\u{FEFF}'              // BOM / ZWNBSP
        )
}

/// Sanitize a captured window title for sending: drop invisible control/format
/// characters and collapse whitespace runs. The raw title is preserved on the
/// snapshot for diagnostics; only the sent fragment is sanitized.
fn sanitize_title(raw: &str) -> String {
    raw.chars()
        .filter(|&c| !is_stripped_invisible(c))
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Why a title context prompt was not sent. Stable diagnostic codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptOmissionReason {
    /// Active-title sharing is disabled by the user.
    SharingDisabled,
    /// No non-empty foreground title was captured.
    NoTitle,
    /// The foreground target was a Nyvox-owned window.
    TargetIsNyvox,
    /// The realtime session shape (continuous / manual-low-delay) cannot carry
    /// a transcription prompt.
    RealtimeContinuousUnsupported,
}

impl PromptOmissionReason {
    pub fn code(self) -> &'static str {
        match self {
            PromptOmissionReason::SharingDisabled => "active-title-sharing-disabled",
            PromptOmissionReason::NoTitle => "no-title",
            PromptOmissionReason::TargetIsNyvox => "target-is-nyvox",
            PromptOmissionReason::RealtimeContinuousUnsupported => {
                "realtime-continuous-does-not-support-prompt"
            }
        }
    }
}

/// Per-session record of how the title context prompt was (or was not) delivered.
/// Kept distinguishable from the saved recognition prompt so diagnostics can show
/// exactly what title context was sent vs omitted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PromptContextDelivery {
    /// Whether the resolved recognition path can carry a prompt field at all.
    pub supported: bool,
    /// Whether a title fragment was built (title present, shared, not Nyvox).
    pub built: bool,
    /// Whether the title fragment was actually sent to the provider.
    pub sent: bool,
    /// The exact title fragment sent, when one was sent.
    pub sent_fragment: Option<String>,
    /// Stable reason when no fragment was sent.
    pub omission_reason: Option<PromptOmissionReason>,
}

impl PromptContextDelivery {
    /// A delivery where the title fragment was sent on a prompt-capable path.
    pub fn sent(fragment: impl Into<String>) -> Self {
        Self {
            supported: true,
            built: true,
            sent: true,
            sent_fragment: Some(fragment.into()),
            omission_reason: None,
        }
    }

    /// A delivery where no fragment was sent, with a stable reason. `supported`
    /// reflects whether the path could have carried a prompt.
    pub fn omitted(supported: bool, reason: PromptOmissionReason) -> Self {
        Self {
            supported,
            built: false,
            sent: false,
            sent_fragment: None,
            omission_reason: Some(reason),
        }
    }
}

/// Combine the active-context fragment and the saved recognition prompt into the
/// single prompt string sent to the provider. The context block leads (stating
/// the foreground app/title), then a blank line, then the user's saved prompt —
/// so the two stay readable and distinguishable; no task/app/tone instructions
/// are added. Returns `None` when both are absent/empty.
pub fn combine_recognition_prompt(
    saved_prompt: Option<&str>,
    context_fragment: Option<&str>,
) -> Option<String> {
    let saved = saved_prompt.map(str::trim).filter(|s| !s.is_empty());
    let context = context_fragment.map(str::trim).filter(|s| !s.is_empty());
    match (context, saved) {
        (Some(c), Some(s)) => Some(format!("{c}\n\n{s}")),
        (Some(c), None) => Some(c.to_owned()),
        (None, Some(s)) => Some(s.to_owned()),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx_with_title(title: &str) -> ActiveApplicationContext {
        ActiveApplicationContext {
            platform: "macos".to_owned(),
            app_name: Some("Safari".to_owned()),
            app_identity: Some("com.apple.Safari".to_owned()),
            pid: Some(123),
            current_title: Some(title.to_owned()),
            focused: FocusedElementContext::default(),
            status: ContextCaptureStatus::Captured,
            fallback_reason: None,
            target_is_nyvox: false,
        }
    }

    #[test]
    fn context_prompt_fragment_states_app_and_title_neutrally() {
        let ctx = ctx_with_title("Pull request #42 - fix realtime transcript - GitHub");
        assert_eq!(
            ctx.context_prompt_fragment().as_deref(),
            Some(
                "User is currently using voice input in:\nApp: Safari\nTitle: Pull request #42 - fix realtime transcript - GitHub"
            )
        );
    }

    #[test]
    fn context_prompt_fragment_omits_app_line_when_app_unknown() {
        let mut ctx = ctx_with_title("Notes");
        ctx.app_name = None;
        assert_eq!(
            ctx.context_prompt_fragment().as_deref(),
            Some("User is currently using voice input in:\nTitle: Notes")
        );
    }

    #[test]
    fn context_prompt_fragment_trims_and_omits_empty() {
        assert_eq!(ctx_with_title("   ").context_prompt_fragment(), None);
        assert_eq!(
            ctx_with_title("  Notes  ")
                .context_prompt_fragment()
                .as_deref(),
            Some("User is currently using voice input in:\nApp: Safari\nTitle: Notes")
        );
    }

    #[test]
    fn context_prompt_fragment_strips_invisible_bidi_controls() {
        // Real-world title from Telegram: name wrapped in LRM + bidi isolates
        // (U+200E, U+2068 … U+2069). The captured title stays raw, but the sent
        // fragment must be clean.
        let raw = "\u{200E}\u{2068}育昌 劉\u{2069}";
        let ctx = ctx_with_title(raw);
        assert_eq!(ctx.current_title.as_deref(), Some(raw)); // capture is faithful
        assert_eq!(
            ctx.context_prompt_fragment().as_deref(),
            Some("User is currently using voice input in:\nApp: Safari\nTitle: 育昌 劉")
        );
        // A title that is only invisible characters yields no fragment.
        assert_eq!(
            ctx_with_title("\u{200E}\u{2069}").context_prompt_fragment(),
            None
        );
    }

    #[test]
    fn context_prompt_fragment_omits_nyvox_target() {
        let ctx = ActiveApplicationContext::nyvox_target("macos");
        assert_eq!(ctx.context_prompt_fragment(), None);
        assert!(ctx.target_is_nyvox);
        assert_eq!(
            ctx.fallback_reason,
            Some(ContextFallbackReason::TargetIsNyvox)
        );
    }

    #[test]
    fn context_prompt_fragment_omits_when_no_title() {
        let ctx = ActiveApplicationContext::unavailable(
            "macos",
            ContextFallbackReason::NoForegroundTarget,
        );
        assert_eq!(ctx.context_prompt_fragment(), None);
    }

    #[test]
    fn context_prompt_respects_sharing_setting() {
        let ctx = ctx_with_title("Inbox - Mail");
        assert_eq!(ctx.context_prompt_if_shared(false), None);
        assert_eq!(
            ctx.context_prompt_if_shared(true).as_deref(),
            Some("User is currently using voice input in:\nApp: Safari\nTitle: Inbox - Mail")
        );
    }

    #[test]
    fn unsupported_platform_is_unavailable() {
        let ctx = ActiveApplicationContext::unsupported();
        assert_eq!(ctx.status, ContextCaptureStatus::Unavailable);
        assert_eq!(
            ctx.fallback_reason,
            Some(ContextFallbackReason::UnsupportedPlatform)
        );
        assert!(!ctx.target_is_nyvox);
    }

    #[test]
    fn combine_prompt_leads_with_context_then_saved_prompt() {
        // Context block leads, blank line, then the saved prompt.
        assert_eq!(
            combine_recognition_prompt(
                Some("請以繁體中文輸出。"),
                Some("User is currently using voice input in:\nApp: Telegram\nTitle: 育昌 劉")
            )
            .as_deref(),
            Some("User is currently using voice input in:\nApp: Telegram\nTitle: 育昌 劉\n\n請以繁體中文輸出。")
        );
        assert_eq!(
            combine_recognition_prompt(Some("請以繁體中文輸出。"), None).as_deref(),
            Some("請以繁體中文輸出。")
        );
        assert_eq!(
            combine_recognition_prompt(None, Some("App: X\nTitle: Y")).as_deref(),
            Some("App: X\nTitle: Y")
        );
        assert_eq!(combine_recognition_prompt(None, None), None);
        assert_eq!(combine_recognition_prompt(Some("  "), Some("  ")), None);
    }

    #[test]
    fn delivery_constructors_record_stable_state() {
        let sent = PromptContextDelivery::sent("Current title: Docs");
        assert!(sent.supported && sent.built && sent.sent);
        assert_eq!(sent.sent_fragment.as_deref(), Some("Current title: Docs"));
        assert!(sent.omission_reason.is_none());

        let omitted = PromptContextDelivery::omitted(
            false,
            PromptOmissionReason::RealtimeContinuousUnsupported,
        );
        assert!(!omitted.sent && !omitted.built && !omitted.supported);
        assert_eq!(
            omitted.omission_reason.map(|r| r.code()),
            Some("realtime-continuous-does-not-support-prompt")
        );
    }
}
