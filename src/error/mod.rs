//! Centralised error types for the entire application.
//!
//! Each sub-system owns its own variant of [`AppError`] and a dedicated
//! domain-error enum so callers can match precisely without leaking
//! implementation details between modules.

use thiserror::Error;

// ─────────────────────────────────────────────────────────────────────────────
// Top-level application error
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Configuration error: {0}")]
    Config(#[from] ConfigError),

    #[error("Audio error: {0}")]
    Audio(#[from] AudioError),

    #[error("Audio output error: {0}")]
    AudioOutput(#[from] AudioOutputError),

    #[error("Transcription error: {0}")]
    Transcription(#[from] TranscriptionError),

    #[error("LLM error: {0}")]
    Llm(#[from] LlmError),

    #[error("TTS error: {0}")]
    Tts(#[from] TtsError),

    #[error("Notification error: {0}")]
    Notification(#[from] NotificationError),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Unexpected error: {0}")]
    Other(String),
}

// ─────────────────────────────────────────────────────────────────────────────
// Domain errors
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("Missing required environment variable '{0}'")]
    MissingEnvVar(String),

    #[error("Invalid value for '{key}': {reason}")]
    InvalidValue { key: String, reason: String },
}

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("No default input device found — ensure a microphone is connected")]
    NoInputDevice,

    #[error("Could not retrieve device name: {0}")]
    DeviceName(String),

    #[error("Could not read default input config: {0}")]
    DefaultConfig(String),

    #[error("Unsupported sample format '{0}'")]
    UnsupportedFormat(String),

    #[error("Failed to build audio input stream: {0}")]
    StreamBuild(String),

    #[error("Failed to start audio stream: {0}")]
    StreamStart(String),

    #[error("Failed to write WAV file: {0}")]
    WavWrite(String),

    #[error("CPAL runtime error: {0}")]
    Cpal(String),
}

#[derive(Debug, Error)]
pub enum AudioOutputError {
    #[error("Output device '{0}' not found — is BlackHole (or your virtual mic) installed?")]
    DeviceNotFound(String),

    #[error("Failed to build output stream: {0}")]
    StreamBuild(String),

    #[error("Failed to start output stream: {0}")]
    StreamStart(String),

    #[error("Failed to enumerate output devices: {0}")]
    DeviceEnum(String),

    #[error("Rodio error: {0}")]
    Rodio(String),
}

#[derive(Debug, Error)]
pub enum TranscriptionError {
    #[error("HTTP request to Whisper API failed: {0}")]
    Http(#[from] reqwest::Error),

    #[error("OpenAI Whisper API error — status {status}: {message}")]
    ApiError { status: u16, message: String },

    #[error("Whisper returned an empty transcript")]
    EmptyTranscript,

    #[error("Failed to parse Whisper response: {0}")]
    ParseError(String),

    #[error("Failed to build multipart form: {0}")]
    FormError(String),
}

/// Errors from LLM (Groq / OpenAI) chat completion.
#[derive(Debug, Error)]
pub enum LlmError {
    #[error("HTTP request to LLM API failed: {0}")]
    Http(#[from] reqwest::Error),

    #[error("LLM API error — status {status}: {message}")]
    ApiError { status: u16, message: String },

    #[error("LLM returned an empty response")]
    EmptyResponse,

    #[error("Failed to parse LLM response: {0}")]
    ParseError(String),
}

/// Errors from TTS (ElevenLabs / OpenAI TTS) synthesis.
#[derive(Debug, Error)]
pub enum TtsError {
    #[error("HTTP request to TTS API failed: {0}")]
    Http(#[from] reqwest::Error),

    #[error("TTS API error — status {status}: {message}")]
    ApiError { status: u16, message: String },

    #[error("TTS returned empty audio")]
    EmptyAudio,

    #[error("Audio decode error: {0}")]
    DecodeError(String),
}

#[derive(Debug, Error)]
pub enum NotificationError {
    #[error("HTTP request to Twilio API failed: {0}")]
    Http(#[from] reqwest::Error),

    #[error("Twilio API error — status {status}: {message}")]
    ApiError { status: u16, message: String },

    #[error("Failed to parse Twilio response: {0}")]
    ParseError(String),
}
