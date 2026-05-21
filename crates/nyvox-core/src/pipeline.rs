use std::time::Instant;

use crate::engine::SpeechRecognitionEngine;
use crate::insertion::{InsertionRequest, InsertionResult, TextInsertionAdapter};
use crate::post_processing::{PostProcessedText, TextPostProcessor, TextProfile};
use crate::session::{CoreVoiceCaptureSession, VoiceCaptureSession};
use crate::settings::VoiceInputSettings;
use crate::types::{
    AudioSegment, RecognitionOptions, SessionEvent, SessionId, StableErrorCode, TranscriptResult,
};

#[derive(Clone)]
pub struct VoiceInputPipeline<'a> {
    pub recognition: &'a dyn SpeechRecognitionEngine,
    pub post_processor: &'a dyn TextPostProcessor,
    pub insertion: &'a dyn TextInsertionAdapter,
    pub settings: VoiceInputSettings,
}

impl<'a> VoiceInputPipeline<'a> {
    pub fn run_with_audio(
        &self,
        audio: &AudioSegment,
    ) -> Result<VoiceInputPipelineResult, StableErrorCode> {
        let mut session = CoreVoiceCaptureSession::new(SessionId(1));
        session.set_activation_mode(self.settings.activation_mode);
        session.start()?;
        session.stop()?;
        session.finish_final_tail()?;

        let options = RecognitionOptions {
            language_preference: self.settings.language,
            model: Some(self.settings.model.clone()),
            prompt: None,
            context_title_prompt: None,
            partial_transcripts: self.settings.partial_transcripts,
        };
        let text_profile = TextProfile {
            language: self.settings.language,
            spoken_punctuation: true,
            vocabulary: true,
            output_script: self.settings.output_script,
            auto_spacing: self.settings.auto_spacing,
            punctuation_width: self.settings.punctuation_width,
        };

        let mut partial_transcripts = Vec::new();
        let transcript = if self.settings.partial_transcripts {
            self.recognition
                .transcribe_stream(audio, &options, &mut |partial| {
                    partial_transcripts.push(partial)
                })?
        } else {
            self.recognition.transcribe_batch(audio, &options)?
        };

        let started_post_processing = Instant::now();
        let final_text = self
            .post_processor
            .process_final(&transcript.text, text_profile);
        let post_processing_elapsed = started_post_processing.elapsed();

        let insertion_result = if final_text.is_empty {
            session.complete()?;
            None
        } else {
            session.begin_insertion()?;
            let result = self.insertion.insert_text(InsertionRequest {
                text: final_text.text.clone(),
                output_mode: self.settings.output_mode,
            });
            session.complete()?;
            Some(result)
        };

        let events = std::iter::from_fn(|| session.next_event()).collect::<Vec<_>>();

        Ok(VoiceInputPipelineResult {
            events,
            transcript,
            partial_transcripts,
            final_text,
            insertion_result,
            post_processing_elapsed,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VoiceInputPipelineResult {
    pub events: Vec<SessionEvent>,
    pub transcript: TranscriptResult,
    pub partial_transcripts: Vec<TranscriptResult>,
    pub final_text: PostProcessedText,
    pub insertion_result: Option<InsertionResult>,
    pub post_processing_elapsed: std::time::Duration,
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use crate::insertion::{InsertionStatus, OutputMode};
    use crate::mocks::{MockInsertionAdapter, MockRecognitionEngine};
    use crate::post_processing::BasicTextPostProcessor;
    use crate::types::{SegmentId, SessionEventKind, TranscriptFinality};

    use super::*;

    #[test]
    fn pipeline_wires_recognition_post_processing_and_mock_insertion() {
        let recognition =
            MockRecognitionEngine::new("  我想用Nyvox comma  ").with_partials(["我想", "用 Nyvox"]);
        let insertion = MockInsertionAdapter::inserted();
        let post_processor = BasicTextPostProcessor::default();
        let pipeline = VoiceInputPipeline {
            recognition: &recognition,
            post_processor: &post_processor,
            insertion: &insertion,
            settings: VoiceInputSettings::default(),
        };
        let audio = AudioSegment::new(SegmentId(1), vec![0; 160], Duration::from_millis(10));

        let result = pipeline.run_with_audio(&audio).unwrap();

        assert_eq!(result.final_text.text, "我想用 Nyvox,");
        assert_eq!(result.partial_transcripts.len(), 2);
        assert_eq!(
            result.partial_transcripts[0].finality,
            TranscriptFinality::Partial { sequence: 1 }
        );
        assert_eq!(
            result
                .insertion_result
                .as_ref()
                .map(|result| &result.status),
            Some(&InsertionStatus::Inserted)
        );
        assert!(result
            .events
            .iter()
            .any(|event| matches!(event.kind, SessionEventKind::StateTransition { .. })));
        assert_eq!(insertion.requests().len(), 1);
    }

    #[test]
    fn pipeline_respects_clipboard_only_output_mode() {
        let recognition = MockRecognitionEngine::new("hello");
        let insertion = MockInsertionAdapter::new(InsertionStatus::CopiedToClipboard);
        let post_processor = BasicTextPostProcessor::default();
        let pipeline = VoiceInputPipeline {
            recognition: &recognition,
            post_processor: &post_processor,
            insertion: &insertion,
            settings: VoiceInputSettings {
                output_mode: OutputMode::ClipboardOnly,
                partial_transcripts: false,
                ..VoiceInputSettings::default()
            },
        };
        let audio = AudioSegment::new(SegmentId(1), vec![0; 160], Duration::from_millis(10));

        let result = pipeline.run_with_audio(&audio).unwrap();

        assert_eq!(
            result
                .insertion_result
                .as_ref()
                .map(|result| &result.status),
            Some(&InsertionStatus::CopiedToClipboard)
        );
        assert_eq!(
            insertion.requests()[0].output_mode,
            OutputMode::ClipboardOnly
        );
    }
}
