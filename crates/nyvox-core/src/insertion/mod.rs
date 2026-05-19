use std::time::Duration;

use crate::types::StableErrorCode;

pub trait TextInsertionAdapter {
    fn insert_text(&self, request: InsertionRequest) -> InsertionResult;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InsertionBackendKind {
    MacosCgEventUnicode,
    MacosPasteboardFallback,
    WindowsStub,
    MacosImkFuture,
    WindowsTsfFuture,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InsertionRequest {
    pub text: String,
    pub output_mode: OutputMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OutputMode {
    AutoInsert,
    ClipboardOnly,
    PreviewFirst,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FocusTarget {
    ExternalApplication,
    NyvoxWindow,
    NoActiveTarget,
}

pub fn output_mode_for_focus(configured: OutputMode, focus: FocusTarget) -> OutputMode {
    match focus {
        FocusTarget::NyvoxWindow => OutputMode::ClipboardOnly,
        FocusTarget::ExternalApplication | FocusTarget::NoActiveTarget => configured,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InsertionResult {
    pub status: InsertionStatus,
    pub preserved_text: String,
    pub elapsed: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InsertionStatus {
    Inserted,
    CopiedToClipboard,
    SkippedEmpty,
    Failed(StableErrorCode),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nyvox_window_focus_forces_clipboard_only() {
        assert_eq!(
            output_mode_for_focus(OutputMode::AutoInsert, FocusTarget::NyvoxWindow),
            OutputMode::ClipboardOnly
        );
    }

    #[test]
    fn external_focus_preserves_configured_mode() {
        assert_eq!(
            output_mode_for_focus(OutputMode::AutoInsert, FocusTarget::ExternalApplication),
            OutputMode::AutoInsert
        );
    }

    #[test]
    fn imk_and_tsf_are_reserved_future_adapter_kinds() {
        assert_ne!(
            InsertionBackendKind::MacosCgEventUnicode,
            InsertionBackendKind::MacosImkFuture
        );
        assert_ne!(
            InsertionBackendKind::WindowsStub,
            InsertionBackendKind::WindowsTsfFuture
        );
    }
}
