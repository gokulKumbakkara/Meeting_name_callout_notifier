//! Application-level state and message types.

use crate::llm::LlmProvider;
use crate::tts::TtsProvider;

// ─────────────────────────────────────────────────────────────────────────────
// AppMode
// ─────────────────────────────────────────────────────────────────────────────

/// Which operating mode the application is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppMode {
    /// Watch for a name and send an SMS alert (original feature).
    NameAlert,
    /// Full AI co-pilot: listen, build context, LLM response, TTS output.
    CoPilot,
}

// ─────────────────────────────────────────────────────────────────────────────
// AppState
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppState {
    // ── Shared ───────────────────────────────────────────────────────────────
    Idle,
    Stopping,
    Error(String),

    // ── Name Alert states ─────────────────────────────────────────────────────
    Recording { window: u32 },
    Transcribing { window: u32 },
    Detecting,
    Notifying,

    // ── Co-pilot states ───────────────────────────────────────────────────────
    CoPilotListening { window: u32 },
    CoPilotTranscribing { window: u32 },
    CoPilotGenerating,
    CoPilotResponseReady,
    CoPilotSpeaking,
}

impl AppState {
    pub fn label(&self) -> String {
        match self {
            Self::Idle                         => "Idle — ready to start".into(),
            Self::Stopping                     => "⏹  Stopping …".into(),
            Self::Error(msg)                   => format!("⚠  Error: {}", msg),
            Self::Recording { window }         => format!("🎙  Recording window #{} …", window),
            Self::Transcribing { window }      => format!("✦  Transcribing #{} (Whisper) …", window),
            Self::Detecting                    => "🔎  Checking for name …".into(),
            Self::Notifying                    => "📱  Sending SMS …".into(),
            Self::CoPilotListening { window }  => format!("👂  Listening — window #{} …", window),
            Self::CoPilotTranscribing { window } => format!("✦  Transcribing #{} …", window),
            Self::CoPilotGenerating            => "🤖  Generating response (LLM) …".into(),
            Self::CoPilotResponseReady         => "💬  Response ready — your turn".into(),
            Self::CoPilotSpeaking              => "🔊  Speaking via virtual mic …".into(),
        }
    }

    pub fn is_running(&self) -> bool {
        !matches!(self, Self::Idle | Self::Stopping | Self::Error(_))
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Commands — UI → Controller
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum AppCommand {
    // Name Alert mode
    Start(MonitorConfig),
    // Co-pilot mode
    StartCoPilot(CoPilotConfig),
    // Shared
    Stop,
    // Co-pilot interactions
    /// User wants the LLM to generate a response right now.
    GenerateResponse,
    /// User approved the given text — play it via TTS → virtual mic.
    SpeakResponse(String),
    /// User dismissed the current suggestion without speaking it.
    DismissResponse,
    /// Clear the conversation context.
    ClearContext,
}

// ─────────────────────────────────────────────────────────────────────────────
// Runtime configs
// ─────────────────────────────────────────────────────────────────────────────

/// Config for Name Alert mode.
#[derive(Debug, Clone)]
pub struct MonitorConfig {
    pub watch_name:          String,
    pub openai_api_key:      String,
    pub whisper_model:       String,
    pub whisper_language:    String,
    pub twilio_account_sid:  String,
    pub twilio_auth_token:   String,
    pub twilio_from_number:  String,
    pub target_phone_number: String,
}

/// Config for AI Co-pilot mode.
#[derive(Debug, Clone)]
pub struct CoPilotConfig {
    // Identity
    pub user_name:    String,
    pub system_prompt: String,

    // Whisper
    pub openai_api_key:   String,
    pub whisper_model:    String,
    pub whisper_language: String,

    // LLM
    pub llm_provider: LlmProvider,
    pub llm_api_key:  String,
    pub llm_model:    String,
    pub llm_base_url: String, // for Custom provider

    // TTS
    pub tts_provider:        TtsProvider,
    pub tts_api_key:         String,
    /// ElevenLabs voice ID or OpenAI voice name.
    pub tts_voice:           String,
    /// ElevenLabs model ID or OpenAI TTS model.
    pub tts_model:           String,

    // Output
    pub virtual_mic_device:  String,
    /// Auto-generate response when user's name is mentioned.
    pub auto_respond_on_name: bool,
    pub watch_name:          String,

    // Context
    pub context_max_turns: usize,

    // Audio
    pub record_seconds: u64,
    pub sample_rate:    u32,
    pub channels:       u16,
}

// ─────────────────────────────────────────────────────────────────────────────
// Status — Controller → UI
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum AppStatus {
    /// Controller state changed.
    StateChanged(AppState),
    /// A log line for the activity panel.
    LogEntry(LogEntry),
    /// A new transcript chunk was added to the context.
    TranscriptChunk(String),
    /// LLM generated a suggested response — show in the response panel.
    CoPilotResponseReady(String),
    /// TTS playback finished.
    CoPilotDoneSpeaking,
}

// ─────────────────────────────────────────────────────────────────────────────
// Log entry
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub level:   LogLevel,
    pub message: String,
}

impl LogEntry {
    pub fn info(msg: impl Into<String>)    -> Self { Self { level: LogLevel::Info,    message: msg.into() } }
    pub fn success(msg: impl Into<String>) -> Self { Self { level: LogLevel::Success, message: msg.into() } }
    pub fn warn(msg: impl Into<String>)    -> Self { Self { level: LogLevel::Warn,    message: msg.into() } }
    pub fn error(msg: impl Into<String>)   -> Self { Self { level: LogLevel::Error,   message: msg.into() } }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogLevel { Info, Success, Warn, Error }
