use crate::insertion::{InsertionRequest, InsertionResult, InsertionStatus, TextInsertionAdapter};
use crate::types::StableErrorCode;

#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsStubInsertionAdapter;

impl TextInsertionAdapter for WindowsStubInsertionAdapter {
    fn insert_text(&self, request: InsertionRequest) -> InsertionResult {
        InsertionResult {
            status: InsertionStatus::Failed(StableErrorCode::PlatformNotSupportedYet),
            preserved_text: request.text,
            elapsed: std::time::Duration::ZERO,
        }
    }
}
