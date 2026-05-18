//! Application settings loaded from environment variables.

use std::env;
use crate::error::ConfigError;

// ─────────────────────────────────────────────────────────────────────────────
// Settings
// ─────────────────────────────────────────────────────────────────────────────

/// Immutable snapshot of all runtime configuration.  Loaded once via
/// [`Settings::load`] and then `Clone`d into each subsystem that needs it.
/// Credentials absent from the environment default to empty string so the
/// GUI can supply them at runtime.
#[derive(Debug, Clone)]
pub struct Settings {
    // ── Whisper (both modes) ─────────────────────────────────────────────────
    pub openai_api_key:   String,
    pub whisper_model:    String,
    pub whisper_language: String,

    // ── Name Alert mode ──────────────────────────────────────────────────────
    pub twilio_account_sid: String,
    pub twilio_auth_token:  String,
    pub twilio_from_number: String,

    // ── AI Co-pilot: LLM ─────────────────────────────────────────────────────
    /// `groq` | `openai` | `custom`
    pub llm_provider:        String,
    pub groq_api_key:        String,
    pub groq_model:          String,
    pub openai_llm_model:    String,
    pub llm_custom_base_url: String,
    pub llm_custom_model:    String,

    // ── AI Co-pilot: TTS ─────────────────────────────────────────────────────
    /// `elevenlabs` | `openai`
    pub tts_provider:        String,
    pub elevenlabs_api_key:  String,
    pub elevenlabs_voice_id: String,
    pub elevenlabs_model_id: String,
    pub openai_tts_model:    String,
    pub openai_tts_voice:    String,

    // ── Virtual mic ──────────────────────────────────────────────────────────
    pub virtual_mic_device: String,

    // ── Co-pilot behaviour ────────────────────────────────────────────────────
    pub context_max_turns:    usize,
    pub copilot_auto_respond: bool,
    pub copilot_system_prompt: String,

    // ── Audio ─────────────────────────────────────────────────────────────────
    pub audio_record_seconds: u64,
    pub audio_sample_rate:    u32,
    pub audio_channels:       u16,

    // ── App ───────────────────────────────────────────────────────────────────
    pub log_level: String,
}

impl Settings {
    /// Return a fully-populated settings struct filled with built-in defaults.
    ///
    /// All API keys default to `""` so the GUI can provide them at runtime.
    pub fn defaults() -> Self {
        Self {
            openai_api_key:       String::new(),
            whisper_model:        "whisper-1".into(),
            whisper_language:     "en".into(),
            twilio_account_sid:   String::new(),
            twilio_auth_token:    String::new(),
            twilio_from_number:   String::new(),
            llm_provider:         "groq".into(),
            groq_api_key:         String::new(),
            groq_model:           "llama-3.3-70b-versatile".into(),
            openai_llm_model:     "gpt-4o-mini".into(),
            llm_custom_base_url:  String::new(),
            llm_custom_model:     "default".into(),
            tts_provider:         "elevenlabs".into(),
            elevenlabs_api_key:   String::new(),
            elevenlabs_voice_id:  String::new(),
            elevenlabs_model_id:  "eleven_multilingual_v2".into(),
            openai_tts_model:     "tts-1".into(),
            openai_tts_voice:     "nova".into(),
            virtual_mic_device:   String::new(),
            context_max_turns:    20,
            copilot_auto_respond: true,
            copilot_system_prompt: String::new(),
            audio_record_seconds: 5,
            audio_sample_rate:    16_000,
            audio_channels:       1,
            log_level:            "info".into(),
        }
    }

    /// Load settings from the environment (sources `.env` first).
    pub fn load() -> Result<Self, ConfigError> {
        let _ = dotenvy::dotenv();

        Ok(Self {
            // Whisper
            openai_api_key:   env_str("OPENAI_API_KEY"),
            whisper_model:    env_str_or("WHISPER_MODEL", "whisper-1"),
            whisper_language: env_str_or("WHISPER_LANGUAGE", "en"),

            // Name Alert
            twilio_account_sid: env_str("TWILIO_ACCOUNT_SID"),
            twilio_auth_token:  env_str("TWILIO_AUTH_TOKEN"),
            twilio_from_number: env_str("TWILIO_FROM_NUMBER"),

            // LLM
            llm_provider:        env_str_or("LLM_PROVIDER", "groq"),
            groq_api_key:        env_str("GROQ_API_KEY"),
            groq_model:          env_str_or("GROQ_MODEL", "llama-3.3-70b-versatile"),
            openai_llm_model:    env_str_or("OPENAI_LLM_MODEL", "gpt-4o-mini"),
            llm_custom_base_url: env_str("LLM_CUSTOM_BASE_URL"),
            llm_custom_model:    env_str_or("LLM_CUSTOM_MODEL", "default"),

            // TTS
            tts_provider:        env_str_or("TTS_PROVIDER", "elevenlabs"),
            elevenlabs_api_key:  env_str("ELEVENLABS_API_KEY"),
            elevenlabs_voice_id: env_str("ELEVENLABS_VOICE_ID"),
            elevenlabs_model_id: env_str_or("ELEVENLABS_MODEL_ID", "eleven_multilingual_v2"),
            openai_tts_model:    env_str_or("OPENAI_TTS_MODEL", "tts-1"),
            openai_tts_voice:    env_str_or("OPENAI_TTS_VOICE", "nova"),

            // Virtual mic
            virtual_mic_device: env_str_or("VIRTUAL_MIC_DEVICE", ""),

            // Co-pilot behaviour
            context_max_turns:    parse_usize("CONTEXT_MAX_TURNS", 20)?,
            copilot_auto_respond: parse_bool("COPILOT_AUTO_RESPOND", true)?,
            copilot_system_prompt: env_str("COPILOT_SYSTEM_PROMPT"),

            // Audio
            audio_record_seconds: parse_u64("AUDIO_RECORD_SECONDS", 5)?,
            audio_sample_rate:    parse_u32("AUDIO_SAMPLE_RATE", 16_000)?,
            audio_channels:       parse_u16("AUDIO_CHANNELS", 1)?,

            log_level: env_str_or("LOG_LEVEL", "info"),
        })
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Helpers
// ─────────────────────────────────────────────────────────────────────────────

fn env_str(key: &str) -> String {
    env::var(key).unwrap_or_default()
}

fn env_str_or(key: &str, default: &str) -> String {
    env::var(key).unwrap_or_else(|_| default.to_owned())
}

fn parse_u64(key: &str, default: u64) -> Result<u64, ConfigError> {
    match env::var(key) {
        Err(_) => Ok(default),
        Ok(v)  => v.trim().parse().map_err(|_| ConfigError::InvalidValue {
            key:    key.into(),
            reason: format!("expected a positive integer, got '{v}'"),
        }),
    }
}

fn parse_u32(key: &str, default: u32) -> Result<u32, ConfigError> {
    match env::var(key) {
        Err(_) => Ok(default),
        Ok(v)  => v.trim().parse().map_err(|_| ConfigError::InvalidValue {
            key:    key.into(),
            reason: format!("expected a positive integer, got '{v}'"),
        }),
    }
}

fn parse_u16(key: &str, default: u16) -> Result<u16, ConfigError> {
    match env::var(key) {
        Err(_) => Ok(default),
        Ok(v)  => v.trim().parse().map_err(|_| ConfigError::InvalidValue {
            key:    key.into(),
            reason: format!("expected 1 or 2, got '{v}'"),
        }),
    }
}

fn parse_usize(key: &str, default: usize) -> Result<usize, ConfigError> {
    match env::var(key) {
        Err(_) => Ok(default),
        Ok(v)  => v.trim().parse().map_err(|_| ConfigError::InvalidValue {
            key:    key.into(),
            reason: format!("expected a positive integer, got '{v}'"),
        }),
    }
}

fn parse_bool(key: &str, default: bool) -> Result<bool, ConfigError> {
    match env::var(key) {
        Err(_) => Ok(default),
        Ok(v)  => match v.trim().to_lowercase().as_str() {
            "true" | "1" | "yes"  => Ok(true),
            "false" | "0" | "no"  => Ok(false),
            _ => Err(ConfigError::InvalidValue {
                key:    key.into(),
                reason: format!("expected true/false, got '{v}'"),
            }),
        },
    }
}
