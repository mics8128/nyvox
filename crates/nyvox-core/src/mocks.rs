use std::cell::RefCell;
use std::time::Duration;

use crate::engine::SpeechRecognitionEngine;
use crate::insertion::{InsertionRequest, InsertionResult, InsertionStatus, TextInsertionAdapter};
use crate::types::{
    AudioSegment, LanguagePreference, RecognitionOptions, RecognitionRequestId, RecognizedLanguage,
    StableErrorCode, TimingMetrics, TranscriptFinality, TranscriptResult,
};

#[derive(Clone, Debug)]
pub struct MockRecognitionEngine {
    response_text: String,
    model: Option<String>,
    request_id: RecognitionRequestId,
    partials: Vec<String>,
    error: Option<StableErrorCode>,
}

impl MockRecognitionEngine {
    pub fn new(response_text: impl Into<String>) -> Self {
        Self {
            response_text: response_text.into(),
            model: Some("mock-recognition".to_owned()),
            request_id: RecognitionRequestId(1),
            partials: Vec::new(),
            error: None,
        }
    }

    pub fn with_partials(mut self, partials: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.partials = partials.into_iter().map(Into::into).collect();
        self
    }

    pub fn with_error(mut self, error: StableErrorCode) -> Self {
        self.error = Some(error);
        self
    }

    fn result(
        &self,
        audio: &AudioSegment,
        options: &RecognitionOptions,
        finality: TranscriptFinality,
        text: String,
    ) -> Result<TranscriptResult, StableErrorCode> {
        if audio.sample_rate_hz != AudioSegment::CANONICAL_SAMPLE_RATE_HZ
            || audio.channels != AudioSegment::CANONICAL_CHANNELS
        {
            return Err(StableErrorCode::UnsupportedAudioFormat);
        }

        if let Some(error) = self.error {
            return Err(error);
        }

        Ok(TranscriptResult {
            request_id: self.request_id,
            text,
            language: Some(RecognizedLanguage {
                primary: match options.language_preference {
                    LanguagePreference::Auto => LanguagePreference::MixedTraditionalChineseEnglish,
                    language => language,
                },
                confidence_millis: Some(1_000),
            }),
            finality,
            timing: TimingMetrics {
                inference: Some(Duration::ZERO),
                total: Some(Duration::ZERO),
                ..TimingMetrics::default()
            },
            model: self.model.clone(),
        })
    }
}

impl Default for MockRecognitionEngine {
    fn default() -> Self {
        Self::new("mock transcript")
    }
}

impl SpeechRecognitionEngine for MockRecognitionEngine {
    fn transcribe_batch(
        &self,
        audio: &AudioSegment,
        options: &RecognitionOptions,
    ) -> Result<TranscriptResult, StableErrorCode> {
        self.result(
            audio,
            options,
            TranscriptFinality::Final,
            self.response_text.clone(),
        )
    }

    fn transcribe_stream(
        &self,
        audio: &AudioSegment,
        options: &RecognitionOptions,
        partial: &mut dyn FnMut(TranscriptResult),
    ) -> Result<TranscriptResult, StableErrorCode> {
        for (index, text) in self.partials.iter().enumerate() {
            partial(self.result(
                audio,
                options,
                TranscriptFinality::Partial {
                    sequence: index as u64 + 1,
                },
                text.clone(),
            )?);
        }

        self.transcribe_batch(audio, options)
    }
}

#[derive(Debug)]
pub struct MockInsertionAdapter {
    status: InsertionStatus,
    elapsed: Duration,
    requests: RefCell<Vec<InsertionRequest>>,
}

impl MockInsertionAdapter {
    pub fn new(status: InsertionStatus) -> Self {
        Self {
            status,
            elapsed: Duration::ZERO,
            requests: RefCell::new(Vec::new()),
        }
    }

    pub fn inserted() -> Self {
        Self::new(InsertionStatus::Inserted)
    }

    pub fn failed(error: StableErrorCode) -> Self {
        Self::new(InsertionStatus::Failed(error))
    }

    pub fn requests(&self) -> Vec<InsertionRequest> {
        self.requests.borrow().clone()
    }
}

impl Default for MockInsertionAdapter {
    fn default() -> Self {
        Self::inserted()
    }
}

impl TextInsertionAdapter for MockInsertionAdapter {
    fn insert_text(&self, request: InsertionRequest) -> InsertionResult {
        let status = if request.text.is_empty() {
            InsertionStatus::SkippedEmpty
        } else {
            self.status.clone()
        };
        let preserved_text = request.text.clone();
        self.requests.borrow_mut().push(request);

        InsertionResult {
            status,
            preserved_text,
            elapsed: self.elapsed,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::engine::SpeechRecognitionEngine;
    use crate::insertion::{OutputMode, TextInsertionAdapter};
    use crate::types::{LanguagePreference, RecognitionOptions, SegmentId};

    use super::*;

    fn options() -> RecognitionOptions {
        RecognitionOptions {
            language_preference: LanguagePreference::MixedTraditionalChineseEnglish,
            model: None,
            prompt: None,
            partial_transcripts: true,
        }
    }

    #[test]
    fn mock_engine_returns_deterministic_batch_result() {
        let engine = MockRecognitionEngine::new("hello nyvox");
        let audio = AudioSegment::new(SegmentId(1), vec![0; 160], Duration::from_millis(10));

        let result = engine.transcribe_batch(&audio, &options()).unwrap();

        assert_eq!(result.text, "hello nyvox");
        assert_eq!(result.finality, TranscriptFinality::Final);
    }

    #[test]
    fn mock_engine_emits_deterministic_partials() {
        let engine = MockRecognitionEngine::new("hello nyvox").with_partials(["hello", " nyvox"]);
        let audio = AudioSegment::new(SegmentId(1), vec![0; 160], Duration::from_millis(10));
        let mut partials = Vec::new();

        let result = engine
            .transcribe_stream(&audio, &options(), &mut |partial| partials.push(partial))
            .unwrap();

        assert_eq!(result.text, "hello nyvox");
        assert_eq!(partials.len(), 2);
        assert_eq!(
            partials[0].finality,
            TranscriptFinality::Partial { sequence: 1 }
        );
    }

    #[test]
    fn mock_insertion_records_successful_insertion() {
        let adapter = MockInsertionAdapter::inserted();

        let result = adapter.insert_text(InsertionRequest {
            text: "final text".to_owned(),
            output_mode: OutputMode::AutoInsert,
        });

        assert_eq!(result.status, InsertionStatus::Inserted);
        assert_eq!(result.preserved_text, "final text");
        assert_eq!(adapter.requests().len(), 1);
    }

    #[test]
    fn mock_insertion_preserves_text_on_failure() {
        let adapter = MockInsertionAdapter::failed(StableErrorCode::InsertionTargetMissing);

        let result = adapter.insert_text(InsertionRequest {
            text: "final text".to_owned(),
            output_mode: OutputMode::AutoInsert,
        });

        assert_eq!(
            result.status,
            InsertionStatus::Failed(StableErrorCode::InsertionTargetMissing)
        );
        assert_eq!(result.preserved_text, "final text");
        assert_eq!(adapter.requests().len(), 1);
    }

    #[test]
    fn mock_insertion_models_no_active_target_as_recoverable_failure() {
        let adapter = MockInsertionAdapter::failed(StableErrorCode::InsertionTargetLost);

        let result = adapter.insert_text(InsertionRequest {
            text: "recover me".to_owned(),
            output_mode: OutputMode::AutoInsert,
        });

        assert_eq!(
            result.status,
            InsertionStatus::Failed(StableErrorCode::InsertionTargetLost)
        );
        assert_eq!(result.preserved_text, "recover me");
    }

    #[test]
    fn mock_insertion_skips_empty_text() {
        let adapter = MockInsertionAdapter::inserted();

        let result = adapter.insert_text(InsertionRequest {
            text: String::new(),
            output_mode: OutputMode::AutoInsert,
        });

        assert_eq!(result.status, InsertionStatus::SkippedEmpty);
        assert_eq!(result.preserved_text, "");
    }
}
