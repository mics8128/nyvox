//! macOS platform adapter boundary.
//!
//! Real Accessibility, CGEvent, pasteboard, Keychain, and TCC bindings arrive in
//! later OpenSpec tasks. This crate currently exposes compile-time boundaries
//! only.

use nyvox_core::insertion::{InsertionRequest, InsertionResult, TextInsertionAdapter};

#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, Default)]
pub struct MacosInsertionAdapter;

#[cfg(target_os = "macos")]
impl TextInsertionAdapter for MacosInsertionAdapter {
    fn insert_text(&self, _request: InsertionRequest) -> InsertionResult {
        unimplemented!("macOS text insertion is task 6.3")
    }
}

#[cfg(not(target_os = "macos"))]
#[derive(Clone, Copy, Debug, Default)]
pub struct MacosInsertionAdapter;

#[cfg(not(target_os = "macos"))]
impl TextInsertionAdapter for MacosInsertionAdapter {
    fn insert_text(&self, request: InsertionRequest) -> InsertionResult {
        InsertionResult {
            status: nyvox_core::insertion::InsertionStatus::Failed(
                nyvox_core::types::StableErrorCode::PlatformNotSupportedYet,
            ),
            preserved_text: request.text,
            elapsed: std::time::Duration::ZERO,
        }
    }
}
