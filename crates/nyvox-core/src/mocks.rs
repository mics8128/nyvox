use std::cell::RefCell;
use std::time::Duration;

use crate::engine::{
    RealtimeAudioFrame, RealtimeRecognitionContract, RealtimeRecognitionEngine,
    RealtimeRecognitionOptions, RealtimeSessionDiagnostics, RealtimeTranscriptEvent,
    RealtimeTranscriptionSession, SpeechRecognitionEngine,
};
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

impl RealtimeRecognitionEngine for MockRecognitionEngine {
    fn realtime_contract(&self) -> RealtimeRecognitionContract {
        RealtimeRecognitionContract::openai_transcription_v1()
    }

    fn open_realtime_session(
        &self,
        _options: &RealtimeRecognitionOptions,
    ) -> Result<Box<dyn RealtimeTranscriptionSession + Send>, StableErrorCode> {
        if let Some(error) = self.error {
            return Err(error);
        }
        Ok(Box::new(MockRealtimeTranscriptionSession::new(
            self.response_text.clone(),
            self.partials.clone(),
        )))
    }
}

#[derive(Clone, Debug)]
pub struct MockRealtimeTranscriptionSession {
    response_text: String,
    partials: Vec<String>,
    appended_frames: u64,
    committed: bool,
    event_index: usize,
    diagnostics: RealtimeSessionDiagnostics,
}

impl MockRealtimeTranscriptionSession {
    pub fn new(response_text: String, partials: Vec<String>) -> Self {
        Self {
            response_text,
            partials,
            appended_frames: 0,
            committed: false,
            event_index: 0,
            diagnostics: RealtimeSessionDiagnostics {
                manual_commit_used: false,
                ..RealtimeSessionDiagnostics::default()
            },
        }
    }
}

impl RealtimeTranscriptionSession for MockRealtimeTranscriptionSession {
    fn append_audio(&mut self, _frame: RealtimeAudioFrame) -> Result<(), StableErrorCode> {
        self.appended_frames += 1;
        self.diagnostics.appended_frames = self.appended_frames;
        Ok(())
    }

    fn commit(&mut self) -> Result<(), StableErrorCode> {
        self.committed = true;
        self.diagnostics.manual_commit_used = true;
        Ok(())
    }

    fn next_event(&mut self) -> Result<Option<RealtimeTranscriptEvent>, StableErrorCode> {
        if self.event_index == 0 {
            self.event_index += 1;
            return Ok(Some(RealtimeTranscriptEvent::Ready {
                session_id: "mock-session".to_owned(),
            }));
        }
        if !self.committed {
            return Ok(None);
        }
        if self.event_index == 1 {
            self.event_index += 1;
            return Ok(Some(RealtimeTranscriptEvent::Committed {
                item_id: "mock-item".to_owned(),
            }));
        }
        let partial_index = self.event_index.saturating_sub(2);
        if let Some(text) = self.partials.get(partial_index) {
            self.event_index += 1;
            return Ok(Some(RealtimeTranscriptEvent::Delta {
                item_id: Some("mock-item".to_owned()),
                text: text.clone(),
                sequence: partial_index as u64 + 1,
            }));
        }
        if self.event_index == self.partials.len() + 2 {
            self.event_index += 1;
            self.diagnostics.item_id_matched = true;
            return Ok(Some(RealtimeTranscriptEvent::Completed {
                item_id: Some("mock-item".to_owned()),
                transcript: self.response_text.clone(),
            }));
        }
        Ok(None)
    }

    fn close(&mut self) -> Result<(), StableErrorCode> {
        Ok(())
    }

    fn diagnostics(&self) -> RealtimeSessionDiagnostics {
        self.diagnostics.clone()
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
            context_title_prompt: None,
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
    fn mock_realtime_session_emits_committed_item_and_matching_final() {
        let engine = MockRecognitionEngine::new("hello nyvox").with_partials(["hello"]);
        let mut session = engine
            .open_realtime_session(&RealtimeRecognitionOptions {
                language_preference: LanguagePreference::English,
                transcription_model: "mock".to_owned(),
                realtime_model: "mock-realtime".to_owned(),
                prompt: None,
                context_title_prompt: None,
                partial_transcripts: true,
                realtime_shape: crate::settings::RealtimeShape::None,
            })
            .unwrap();

        assert!(matches!(
            session.next_event().unwrap(),
            Some(RealtimeTranscriptEvent::Ready { .. })
        ));
        session
            .append_audio(RealtimeAudioFrame {
                pcm_i16: vec![0; 240],
                format: crate::audio::CapturedAudioFormat {
                    sample_rate_hz: 24_000,
                    channels: 1,
                },
                capture_time: Duration::from_millis(10),
            })
            .unwrap();
        session.commit().unwrap();
        assert!(matches!(
            session.next_event().unwrap(),
            Some(RealtimeTranscriptEvent::Committed { .. })
        ));
        assert!(matches!(
            session.next_event().unwrap(),
            Some(RealtimeTranscriptEvent::Delta { .. })
        ));
        assert!(matches!(
            session.next_event().unwrap(),
            Some(RealtimeTranscriptEvent::Completed { transcript, .. }) if transcript == "hello nyvox"
        ));
        assert!(session.diagnostics().manual_commit_used);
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
