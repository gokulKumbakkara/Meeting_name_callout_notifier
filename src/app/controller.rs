//! Application controller — central orchestration layer.
//!
//! Runs as a long-lived Tokio task.  Listens for [`AppCommand`]s from the UI,
//! drives either the **Name Alert** or the **AI Co-pilot** recording loop, and
//! emits [`AppStatus`] updates back to the UI.

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

use crossbeam_channel::{Receiver, Sender};
use tokio::task;

use crate::app::state::{
    AppCommand, AppState, AppStatus, CoPilotConfig, LogEntry, MonitorConfig,
};
use crate::audio::{AudioConfig, AudioRecorder};
use crate::audio_output::VirtualMicPlayer;
use crate::config::Settings;
use crate::context::ConversationContext;
use crate::detection::NameDetector;
use crate::llm::LlmService;
use crate::notification::{NotificationPayload, NotificationService, TwilioService};
use crate::transcription::{TranscriptionService, WhisperService};
use crate::tts::TtsService;

// ─────────────────────────────────────────────────────────────────────────────
// AppController
// ─────────────────────────────────────────────────────────────────────────────

pub struct AppController {
    settings:  Settings,
    cmd_rx:    Receiver<AppCommand>,
    status_tx: Sender<AppStatus>,
    pub stop_flag: Arc<AtomicBool>,
}

impl AppController {
    pub fn new(
        settings:  Settings,
        cmd_rx:    Receiver<AppCommand>,
        status_tx: Sender<AppStatus>,
    ) -> Self {
        Self {
            settings,
            cmd_rx,
            status_tx,
            stop_flag: Arc::new(AtomicBool::new(false)),
        }
    }

    fn emit(&self, status: AppStatus) {
        let _ = self.status_tx.send(status);
    }
    fn emit_state(&self, s: AppState)   { self.emit(AppStatus::StateChanged(s)); }
    fn emit_log(&self, e: LogEntry)     { self.emit(AppStatus::LogEntry(e)); }

    // ── Main event loop ───────────────────────────────────────────────────────

    pub async fn run(self) {
        loop {
            let cmd = match self.cmd_rx.recv() {
                Ok(c)  => c,
                Err(_) => { log::info!("Command channel closed."); return; }
            };
            match cmd {
                AppCommand::Start(cfg) => {
                    self.stop_flag.store(false, Ordering::SeqCst);
                    self.run_name_alert(cfg).await;
                }
                AppCommand::StartCoPilot(cfg) => {
                    self.stop_flag.store(false, Ordering::SeqCst);
                    self.run_copilot(cfg).await;
                }
                AppCommand::Stop => {} // nothing running
                _ => {}
            }
        }
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Name Alert loop (original feature)
    // ─────────────────────────────────────────────────────────────────────────

    async fn run_name_alert(&self, cfg: MonitorConfig) {
        log::info!("Name Alert started — watching for '{}'", cfg.watch_name);
        self.emit_log(LogEntry::info(format!(
            "Name Alert started — watching for \"{}\"",
            cfg.watch_name
        )));

        let transcription_svc: Box<dyn TranscriptionService> =
            Box::new(WhisperService::new(&cfg.openai_api_key, &cfg.whisper_model, &cfg.whisper_language));

        let notification_svc: Box<dyn NotificationService> =
            Box::new(TwilioService::new(&cfg.twilio_account_sid, &cfg.twilio_auth_token, &cfg.twilio_from_number));

        let detector = NameDetector::new(&cfg.watch_name);

        let audio_cfg = AudioConfig {
            record_seconds: self.settings.audio_record_seconds,
            sample_rate:    self.settings.audio_sample_rate,
            channels:       self.settings.audio_channels,
        };

        let mut window: u32 = 0;

        loop {
            if self.check_stop() { break; }
            if let Ok(AppCommand::Stop) = self.cmd_rx.try_recv() {
                self.stop_flag.store(true, Ordering::SeqCst); break;
            }

            window += 1;
            self.emit_state(AppState::Recording { window });

            let audio = match self.record_audio(audio_cfg).await {
                Ok(a)  => a,
                Err(e) => { self.fatal(e); return; }
            };

            if self.check_stop() { break; }
            self.emit_state(AppState::Transcribing { window });

            let transcript = match transcription_svc.transcribe(&audio).await {
                Ok(t) => t,
                Err(crate::error::TranscriptionError::EmptyTranscript) => {
                    self.emit_log(LogEntry::warn("No speech in this window.")); continue;
                }
                Err(e) => { self.fatal(e.to_string()); return; }
            };

            self.emit_log(LogEntry::info(format!("Transcript: \"{}\"", transcript)));
            self.emit_state(AppState::Detecting);

            if detector.is_mentioned(&transcript) {
                self.emit_log(LogEntry::success(format!(
                    "🔔 \"{}\" detected!", cfg.watch_name
                )));
                self.emit_state(AppState::Notifying);

                let payload = NotificationPayload {
                    to:   cfg.target_phone_number.clone(),
                    body: format!(
                        "Your name \"{}\" was called in the meeting. Please respond.",
                        cfg.watch_name
                    ),
                };
                match notification_svc.send(&payload).await {
                    Ok(_)  => self.emit_log(LogEntry::success("SMS sent.")),
                    Err(e) => self.emit_log(LogEntry::error(format!("SMS failed: {}", e))),
                }
            } else {
                self.emit_log(LogEntry::info("Name not mentioned."));
            }
        }

        self.emit_state(AppState::Idle);
        log::info!("Name Alert loop exited.");
    }

    // ─────────────────────────────────────────────────────────────────────────
    // AI Co-pilot loop
    // ─────────────────────────────────────────────────────────────────────────

    async fn run_copilot(&self, cfg: CoPilotConfig) {
        log::info!("AI Co-pilot started for user '{}'", cfg.user_name);
        self.emit_log(LogEntry::info(format!(
            "AI Co-pilot started — persona: \"{}\"", cfg.user_name
        )));

        // Build services from config.
        let transcription_svc: Box<dyn TranscriptionService> =
            Box::new(WhisperService::new(&cfg.openai_api_key, &cfg.whisper_model, &cfg.whisper_language));

        let llm_svc: Box<dyn LlmService> =
            cfg.llm_provider.build(&cfg.llm_api_key, &cfg.llm_model);

        let tts_svc: Box<dyn TtsService> =
            cfg.tts_provider.build(&cfg.tts_api_key, &cfg.tts_voice, &cfg.tts_model);

        let detector = NameDetector::new(&cfg.watch_name);

        // Build initial system prompt.
        let system_prompt = if cfg.system_prompt.is_empty() {
            format!(
                "You are {name} participating in a meeting. \
                 Respond naturally, concisely, and in first person as {name}. \
                 Keep replies under 3 sentences unless detail is explicitly requested.",
                name = cfg.user_name
            )
        } else {
            cfg.system_prompt.clone()
        };

        // Shared conversation context.
        let context = Arc::new(Mutex::new(ConversationContext::new(
            cfg.context_max_turns,
            Some(system_prompt),
        )));

        let audio_cfg = AudioConfig {
            record_seconds: cfg.record_seconds,
            sample_rate:    cfg.sample_rate,
            channels:       cfg.channels,
        };

        let virtual_mic = VirtualMicPlayer::new(
            if cfg.virtual_mic_device.is_empty() { None } else { Some(cfg.virtual_mic_device.clone()) }
        );

        let mut window: u32 = 0;

        // ── Main loop ─────────────────────────────────────────────────────────
        loop {
            if self.check_stop() { break; }

            // Poll for UI commands (non-blocking).
            match self.cmd_rx.try_recv() {
                Ok(AppCommand::Stop) => {
                    self.stop_flag.store(true, Ordering::SeqCst);
                    break;
                }
                Ok(AppCommand::GenerateResponse) => {
                    // User manually triggered a response.
                    self.generate_and_emit_response(
                        &*llm_svc,
                        &context,
                    ).await;
                    continue;
                }
                Ok(AppCommand::SpeakResponse(text)) => {
                    self.speak_response(
                        &text,
                        &*tts_svc,
                        &virtual_mic,
                        &context,
                    ).await;
                    continue;
                }
                Ok(AppCommand::DismissResponse) => {
                    self.emit_log(LogEntry::info("Response dismissed."));
                    self.emit_state(AppState::CoPilotListening { window });
                    continue;
                }
                Ok(AppCommand::ClearContext) => {
                    context.lock().unwrap().clear();
                    self.emit_log(LogEntry::info("Conversation context cleared."));
                    continue;
                }
                _ => {}
            }

            window += 1;
            self.emit_state(AppState::CoPilotListening { window });

            // ── Record ────────────────────────────────────────────────────────
            let audio = match self.record_audio(audio_cfg).await {
                Ok(a)  => a,
                Err(e) => { self.fatal(e); return; }
            };

            if self.check_stop() { break; }

            // ── Transcribe ────────────────────────────────────────────────────
            self.emit_state(AppState::CoPilotTranscribing { window });

            let transcript = match transcription_svc.transcribe(&audio).await {
                Ok(t) => t,
                Err(crate::error::TranscriptionError::EmptyTranscript) => {
                    self.emit_log(LogEntry::info("(silence)"));
                    continue;
                }
                Err(e) => { self.fatal(e.to_string()); return; }
            };

            self.emit_log(LogEntry::info(format!("Heard: \"{}\"", transcript)));
            self.emit(AppStatus::TranscriptChunk(transcript.clone()));

            // ── Add to context ────────────────────────────────────────────────
            context.lock().unwrap().add_user(&transcript);

            // ── Auto-respond if name mentioned ────────────────────────────────
            if cfg.auto_respond_on_name && detector.is_mentioned(&transcript) {
                self.emit_log(LogEntry::success(format!(
                    "💬 Name \"{}\" detected — generating response …",
                    cfg.watch_name
                )));
                self.generate_and_emit_response(&*llm_svc, &context).await;
            } else {
                self.emit_state(AppState::CoPilotListening { window });
            }
        }

        self.emit_state(AppState::Idle);
        log::info!("Co-pilot loop exited.");
    }

    // ── Co-pilot helpers ──────────────────────────────────────────────────────

    async fn generate_and_emit_response(
        &self,
        llm:     &dyn LlmService,
        context: &Arc<Mutex<ConversationContext>>,
    ) {
        self.emit_state(AppState::CoPilotGenerating);

        let messages = context.lock().unwrap().to_messages();

        match llm.complete(&messages).await {
            Ok(response) => {
                self.emit_state(AppState::CoPilotResponseReady);
                self.emit_log(LogEntry::success(format!("LLM: \"{}\"", response)));
                self.emit(AppStatus::CoPilotResponseReady(response));
            }
            Err(e) => {
                self.emit_log(LogEntry::error(format!("LLM error: {}", e)));
                self.emit_state(AppState::CoPilotListening { window: 0 });
            }
        }
    }

    async fn speak_response(
        &self,
        text:       &str,
        tts:        &dyn TtsService,
        player:     &VirtualMicPlayer,
        context:    &Arc<Mutex<ConversationContext>>,
    ) {
        self.emit_state(AppState::CoPilotSpeaking);
        self.emit_log(LogEntry::info(format!("Speaking: \"{}\"", text)));

        match tts.synthesize(text).await {
            Ok(pcm) => {
                // Record the response in context before playing.
                context.lock().unwrap().add_assistant(text);

                // Clone the player (cheap — it only holds the device name string)
                // so the owned copy can be moved into the `spawn_blocking` closure.
                let player_owned = player.clone();

                // Play in a blocking thread so the async executor isn't blocked.
                let result = task::spawn_blocking(move || {
                    player_owned.play(&pcm)
                }).await;

                match result {
                    Ok(Ok(_)) => {
                        self.emit_log(LogEntry::success("Spoken via virtual mic."));
                        self.emit(AppStatus::CoPilotDoneSpeaking);
                    }
                    Ok(Err(e)) => {
                        self.emit_log(LogEntry::error(format!("Playback error: {}", e)));
                    }
                    Err(e) => {
                        self.emit_log(LogEntry::error(format!("Playback task panicked: {}", e)));
                    }
                }
            }
            Err(e) => {
                self.emit_log(LogEntry::error(format!("TTS error: {}", e)));
            }
        }

        self.emit_state(AppState::CoPilotListening { window: 0 });
    }

    // ── Shared helpers ────────────────────────────────────────────────────────

    async fn record_audio(&self, cfg: AudioConfig) -> Result<crate::audio::AudioBuffer, String> {
        let stop = Arc::clone(&self.stop_flag);
        task::spawn_blocking(move || {
            AudioRecorder::new(cfg).record(stop)
        })
        .await
        .map_err(|e| format!("Recorder task panicked: {}", e))?
        .map_err(|e| e.to_string())
    }

    fn check_stop(&self) -> bool {
        self.stop_flag.load(Ordering::Relaxed)
    }

    fn fatal(&self, msg: impl Into<String>) {
        let msg = msg.into();
        log::error!("{}", msg);
        self.emit_log(LogEntry::error(&msg));
        self.emit_state(AppState::Error(msg));
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Entry point
// ─────────────────────────────────────────────────────────────────────────────

pub fn run(
    settings:  Settings,
    cmd_rx:    Receiver<AppCommand>,
    status_tx: Sender<AppStatus>,
) -> Arc<AtomicBool> {
    let ctrl      = AppController::new(settings, cmd_rx, status_tx);
    let stop_flag = Arc::clone(&ctrl.stop_flag);
    tokio::spawn(async move { ctrl.run().await });
    stop_flag
}
