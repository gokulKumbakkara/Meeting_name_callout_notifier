//! OpenAI TTS service.
//!
//! Calls `POST https://api.openai.com/v1/audio/speech` with
//! `response_format=pcm` (24 kHz signed-16 mono PCM, no container).
//!
//! Available voices: alloy, echo, fable, onyx, nova, shimmer.
//!
//! # Reference
//! <https://platform.openai.com/docs/api-reference/audio/createSpeech>

use async_trait::async_trait;
use reqwest::{Client, StatusCode};
use serde::Serialize;

use crate::error::TtsError;
use crate::tts::service::{PcmAudio, TtsService};

// ─────────────────────────────────────────────────────────────────────────────
// Request shape
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
struct SpeechRequest<'a> {
    model:           &'a str,
    input:           &'a str,
    voice:           &'a str,
    response_format: &'static str,
    /// 0.25 – 4.0.
    speed:           f32,
}

// ─────────────────────────────────────────────────────────────────────────────
// OpenAiTtsService
// ─────────────────────────────────────────────────────────────────────────────

/// Synthesises speech using OpenAI TTS standard voices.
///
/// Use this when you don't have a cloned voice, or as a fallback.
pub struct OpenAiTtsService {
    api_key: String,
    model:   String,
    /// One of: `alloy`, `echo`, `fable`, `onyx`, `nova`, `shimmer`.
    voice:   String,
    speed:   f32,
    client:  Client,
}

impl OpenAiTtsService {
    const ENDPOINT: &'static str = "https://api.openai.com/v1/audio/speech";
    /// `pcm` returns raw signed-16 PCM at 24 kHz, no container.
    const SAMPLE_RATE: u32 = 24_000;

    pub fn new(
        api_key: impl Into<String>,
        model:   impl Into<String>,
        voice:   impl Into<String>,
    ) -> Self {
        Self {
            api_key: api_key.into(),
            model:   model.into(),
            voice:   voice.into(),
            speed:   1.0,
            client:  Client::new(),
        }
    }
}

#[async_trait]
impl TtsService for OpenAiTtsService {
    async fn synthesize(&self, text: &str) -> Result<PcmAudio, TtsError> {
        log::debug!(
            "OpenAI TTS: model={}, voice={}, chars={}",
            self.model,
            self.voice,
            text.len()
        );

        let body = SpeechRequest {
            model:           &self.model,
            input:           text,
            voice:           &self.voice,
            response_format: "pcm",
            speed:           self.speed,
        };

        let response = self
            .client
            .post(Self::ENDPOINT)
            .bearer_auth(&self.api_key)
            .json(&body)
            .send()
            .await?;

        let status = response.status();

        if status == StatusCode::OK {
            let bytes = response.bytes().await?;

            if bytes.is_empty() {
                return Err(TtsError::EmptyAudio);
            }

            let samples: Vec<i16> = bytes
                .chunks(2)
                .filter(|c| c.len() == 2)
                .map(|c| i16::from_le_bytes([c[0], c[1]]))
                .collect();

            log::info!(
                "OpenAI TTS: received {:.2}s of audio ({} samples @ {}Hz)",
                samples.len() as f64 / Self::SAMPLE_RATE as f64,
                samples.len(),
                Self::SAMPLE_RATE
            );

            Ok(PcmAudio::new(samples, Self::SAMPLE_RATE, 1))
        } else {
            let raw = response.text().await.unwrap_or_default();
            Err(TtsError::ApiError {
                status:  status.as_u16(),
                message: raw,
            })
        }
    }
}
