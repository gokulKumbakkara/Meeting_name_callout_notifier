//! TTS provider selection — user-facing enum and factory.

use crate::tts::{
    elevenlabs::ElevenLabsService,
    openai_tts::OpenAiTtsService,
    service::TtsService,
};

// ─────────────────────────────────────────────────────────────────────────────
// TtsProvider enum
// ─────────────────────────────────────────────────────────────────────────────

/// Supported TTS providers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TtsProvider {
    /// ElevenLabs — highest quality, supports voice cloning. Default.
    ElevenLabs,
    /// OpenAI TTS — standard preset voices (`alloy`, `nova`, etc.).
    OpenAiTts,
}

impl TtsProvider {
    pub fn display_name(&self) -> &str {
        match self {
            Self::ElevenLabs => "ElevenLabs (voice clone)",
            Self::OpenAiTts  => "OpenAI TTS",
        }
    }

    pub fn all() -> &'static [TtsProvider] {
        &[TtsProvider::ElevenLabs, TtsProvider::OpenAiTts]
    }

    /// Construct a boxed [`TtsService`] from provider-specific credentials.
    ///
    /// - `api_key`        — ElevenLabs key  **or**  OpenAI key.
    /// - `voice_or_model` — ElevenLabs voice ID  **or**  OpenAI voice name.
    /// - `model`          — ElevenLabs model ID (e.g. `eleven_multilingual_v2`)
    ///                      **or** OpenAI TTS model (`tts-1` / `tts-1-hd`).
    pub fn build(
        &self,
        api_key:        impl Into<String>,
        voice_or_model: impl Into<String>,
        model:          impl Into<String>,
    ) -> Box<dyn TtsService> {
        match self {
            Self::ElevenLabs => Box::new(ElevenLabsService::new(
                api_key,
                voice_or_model, // voice_id
                model,          // model_id
            )),
            Self::OpenAiTts => Box::new(OpenAiTtsService::new(
                api_key,
                model,          // tts-1 or tts-1-hd
                voice_or_model, // voice name
            )),
        }
    }
}

impl std::fmt::Display for TtsProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.display_name())
    }
}
