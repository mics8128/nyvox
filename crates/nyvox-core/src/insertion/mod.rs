use std::time::Duration;

use crate::types::StableErrorCode;

pub trait TextInsertionAdapter {
    fn insert_text(&self, request: InsertionRequest) -> InsertionResult;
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
