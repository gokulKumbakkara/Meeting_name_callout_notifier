//! OpenAI Whisper transcription service.
//!
//! Sends audio to `POST https://api.openai.com/v1/audio/transcriptions` using
//! a multipart form upload and returns the transcript text.
//!
//! Whisper is the current state-of-the-art open-source speech recognition
//! model; the hosted API supports 99+ languages, punctuation, and runs in
//! ~real-time.
//!
//! # Reference
//! <https://platform.openai.com/docs/api-reference/audio/createTranscription>

use async_trait::async_trait;
use reqwest::{
    multipart::{Form, Part},
    Client, StatusCode,
};
use serde::Deserialize;

use crate::audio::AudioBuffer;
use crate::error::TranscriptionError;
use crate::transcription::service::TranscriptionService;

// ─────────────────────────────────────────────────────────────────────────────
// Response shapes
// ─────────────────────────────────────────────────────────────────────────────

/// Successful Whisper response (`verbose_json` format).
#[derive(Debug, Deserialize)]
struct WhisperResponse {
    text: String,
}

/// Error response shape returned by the OpenAI API.
#[derive(Debug, Deserialize)]
struct OpenAiErrorEnvelope {
    error: OpenAiErrorBody,
}

#[derive(Debug, Deserialize)]
struct OpenAiErrorBody {
    message: String,
}

// ─────────────────────────────────────────────────────────────────────────────
// WhisperService
// ─────────────────────────────────────────────────────────────────────────────

/// Transcribes audio using the OpenAI Whisper API.
pub struct WhisperService {
    api_key: String,
    model: String,
    language: String,
    client: Client,
}

impl WhisperService {
    const ENDPOINT: &'static str =
        "https://api.openai.com/v1/audio/transcriptions";

    /// Construct a new service.
    ///
    /// - `api_key`  — `OPENAI_API_KEY` (Bearer token)
    /// - `model`    — e.g. `"whisper-1"` (current production model)
    /// - `language` — BCP-47 hint e.g. `"en"`, `"en-IN"`, `""` for auto-detect
    pub fn new(
        api_key: impl Into<String>,
        model: impl Into<String>,
        language: impl Into<String>,
    ) -> Self {
        Self {
            api_key: api_key.into(),
            model: model.into(),
            language: language.into(),
            client: Client::new(),
        }
    }

    /// Build the WAV bytes from an [`AudioBuffer`] for upload.
    ///
    /// We produce a proper RIFF/WAV container so Whisper can auto-detect
    /// the sample rate and channel layout without additional metadata fields.
    fn build_wav_bytes(buffer: &AudioBuffer) -> Result<Vec<u8>, TranscriptionError> {
        use hound::{SampleFormat, WavSpec, WavWriter};
        use std::io::Cursor;

        let spec = WavSpec {
            channels:        buffer.channels,
            sample_rate:     buffer.sample_rate,
            bits_per_sample: 16,
            sample_format:   SampleFormat::Int,
        };

        // Write into an in-memory cursor — no disk I/O required for the API call.
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut writer = WavWriter::new(&mut cursor, spec)
                .map_err(|e| TranscriptionError::FormError(e.to_string()))?;

            for &sample in &buffer.samples {
                writer
                    .write_sample(sample)
                    .map_err(|e| TranscriptionError::FormError(e.to_string()))?;
            }
            writer
                .finalize()
                .map_err(|e| TranscriptionError::FormError(e.to_string()))?;
        }

        Ok(cursor.into_inner())
    }
}

#[async_trait]
impl TranscriptionService for WhisperService {
    async fn transcribe(
        &self,
        buffer: &AudioBuffer,
    ) -> Result<String, TranscriptionError> {
        log::debug!(
            "Transcribing {}ms of audio ({} samples @ {}Hz) via Whisper",
            buffer.samples.len() as u64 * 1000
                / buffer.sample_rate as u64
                / buffer.channels as u64,
            buffer.samples.len(),
            buffer.sample_rate
        );

        let wav_bytes = Self::build_wav_bytes(buffer)?;

        // Build multipart form.
        let audio_part = Part::bytes(wav_bytes)
            .file_name("audio.wav")
            .mime_str("audio/wav")
            .map_err(|e| TranscriptionError::FormError(e.to_string()))?;

        let mut form = Form::new()
            .text("model", self.model.clone())
            .text("response_format", "json")
            .part("file", audio_part);

        if !self.language.is_empty() {
            form = form.text("language", self.language.clone());
        }

        let response = self
            .client
            .post(Self::ENDPOINT)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .multipart(form)
            .send()
            .await?;

        let status = response.status();

        if status == StatusCode::OK {
            let body: WhisperResponse =
                response.json().await.map_err(|e| {
                    TranscriptionError::ParseError(e.to_string())
                })?;

            let text = body.text.trim().to_owned();
            if text.is_empty() {
                return Err(TranscriptionError::EmptyTranscript);
            }

            log::info!("Transcript: {}", text);
            Ok(text)
        } else {
            // Try to parse the error body; fall back to a plain status message.
            let raw = response.text().await.unwrap_or_default();
            let message = serde_json::from_str::<OpenAiErrorEnvelope>(&raw)
                .map(|env| env.error.message)
                .unwrap_or_else(|_| raw);

            Err(TranscriptionError::ApiError {
                status: status.as_u16(),
                message,
            })
        }
    }
}
