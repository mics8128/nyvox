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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::insertion::OutputMode;

    #[test]
    fn windows_stub_returns_stable_not_supported_error_and_preserves_text() {
        let adapter = WindowsStubInsertionAdapter;

        let result = adapter.insert_text(InsertionRequest {
            text: "final text".to_owned(),
            output_mode: OutputMode::AutoInsert,
        });

        assert_eq!(
            result.status,
            InsertionStatus::Failed(StableErrorCode::PlatformNotSupportedYet)
        );
        assert_eq!(result.preserved_text, "final text");
    }
}
