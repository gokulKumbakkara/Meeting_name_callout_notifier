//! ElevenLabs voice synthesis service.
//!
//! Calls `POST https://api.elevenlabs.io/v1/text-to-speech/{voice_id}`
//! with `output_format=pcm_22050` to get raw signed-16 PCM back — no
//! audio decoding step needed.
//!
//! The user's cloned voice is identified by its `voice_id`, obtained from
//! the ElevenLabs console after voice training.
//!
//! # Reference
//! <https://elevenlabs.io/docs/api-reference/text-to-speech>

use async_trait::async_trait;
use reqwest::{Client, StatusCode};
use serde::Serialize;

use crate::error::TtsError;
use crate::tts::service::{PcmAudio, TtsService};

// ─────────────────────────────────────────────────────────────────────────────
// Request shape
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
struct TtsRequest<'a> {
    text:     &'a str,
    /// `eleven_multilingual_v2` is ElevenLabs' current best model.
    model_id: &'a str,
    voice_settings: VoiceSettings,
}

#[derive(Debug, Serialize)]
struct VoiceSettings {
    /// 0.0 – 1.0.  Higher = more consistent delivery.
    stability:        f32,
    /// 0.0 – 1.0.  Higher = closer to original voice.
    similarity_boost: f32,
    /// 0.0 – 1.0.  Adds expressiveness.
    style:            f32,
    use_speaker_boost: bool,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            stability:         0.50,
            similarity_boost:  0.80,
            style:             0.20,
            use_speaker_boost: true,
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// ElevenLabsService
// ─────────────────────────────────────────────────────────────────────────────

/// Synthesises speech using a user-cloned ElevenLabs voice.
pub struct ElevenLabsService {
    api_key:  String,
    voice_id: String,
    model_id: String,
    client:   Client,
}

impl ElevenLabsService {
    const BASE_URL: &'static str = "https://api.elevenlabs.io/v1";
    /// Raw 16-bit PCM at 22 050 Hz — avoids MP3 decoding.
    const OUTPUT_FORMAT: &'static str = "pcm_22050";
    const SAMPLE_RATE: u32 = 22_050;

    /// Create a new service.
    ///
    /// - `api_key`  — ElevenLabs API key (`xi-api-key` header).
    /// - `voice_id` — ID of the cloned voice (from ElevenLabs console).
    /// - `model_id` — e.g. `"eleven_multilingual_v2"` (current best).
    pub fn new(
        api_key:  impl Into<String>,
        voice_id: impl Into<String>,
        model_id: impl Into<String>,
    ) -> Self {
        Self {
            api_key:  api_key.into(),
            voice_id: voice_id.into(),
            model_id: model_id.into(),
            client:   Client::new(),
        }
    }
}

#[async_trait]
impl TtsService for ElevenLabsService {
    async fn synthesize(&self, text: &str) -> Result<PcmAudio, TtsError> {
        let url = format!(
            "{}/text-to-speech/{}?output_format={}",
            Self::BASE_URL,
            self.voice_id,
            Self::OUTPUT_FORMAT
        );

        log::debug!(
            "ElevenLabs TTS: voice={}, model={}, chars={}",
            self.voice_id,
            self.model_id,
            text.len()
        );

        let body = TtsRequest {
            text,
            model_id: &self.model_id,
            voice_settings: VoiceSettings::default(),
        };

        let response = self
            .client
            .post(&url)
            .header("xi-api-key", &self.api_key)
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await?;

        let status = response.status();

        if status == StatusCode::OK {
            let bytes = response.bytes().await?;

            if bytes.is_empty() {
                return Err(TtsError::EmptyAudio);
            }

            // Raw PCM bytes → Vec<i16> (little-endian pairs).
            let samples: Vec<i16> = bytes
                .chunks(2)
                .filter(|c| c.len() == 2)
                .map(|c| i16::from_le_bytes([c[0], c[1]]))
                .collect();

            log::info!(
                "ElevenLabs TTS: received {:.2}s of audio ({} samples)",
                samples.len() as f64 / Self::SAMPLE_RATE as f64,
                samples.len()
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
