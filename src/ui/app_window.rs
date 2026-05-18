//! Main application window — implements [`eframe::App`].

use std::sync::{atomic::Ordering, Arc};
use std::sync::atomic::AtomicBool;

use arboard;
use crossbeam_channel::{Receiver, Sender, TryRecvError};
use egui::{
    vec2, Align, Color32, Frame, Layout, Margin, RichText,
    Rounding, ScrollArea, Stroke, Ui,
};

use crate::app::state::{
    AppCommand, AppMode, AppState, AppStatus, CoPilotConfig,
    LogEntry, LogLevel, MonitorConfig,
};
use crate::audio_output::list_output_devices;
use crate::config::Settings;
use crate::llm::LlmProvider;
use crate::tts::TtsProvider;
use crate::ui::theme::Palette;

// ─────────────────────────────────────────────────────────────────────────────
// AppWindow
// ─────────────────────────────────────────────────────────────────────────────

pub struct AppWindow {
    // Channels
    cmd_tx:    Sender<AppCommand>,
    status_rx: Receiver<AppStatus>,
    stop_flag: Arc<AtomicBool>,

    // State
    app_state:   AppState,
    active_mode: AppMode,
    log:         Vec<LogEntry>,

    // ── Name Alert fields ─────────────────────────────────────────────────────
    na_watch_name:    String,
    na_openai_key:    String,
    na_whisper_model: String,
    na_whisper_lang:  String,
    na_twilio_sid:    String,
    na_twilio_auth:   String,
    na_twilio_from:   String,
    na_target_phone:  String,

    // ── Co-pilot fields ───────────────────────────────────────────────────────
    cp_user_name:     String,
    cp_system_prompt: String,

    cp_openai_key:    String,
    cp_whisper_model: String,
    cp_whisper_lang:  String,

    cp_llm_provider:  LlmProvider,
    cp_llm_api_key:   String,
    cp_llm_model:     String,
    cp_llm_base_url:  String,

    cp_tts_provider:  TtsProvider,
    cp_tts_api_key:   String,
    cp_tts_voice:     String,
    cp_tts_model:     String,

    cp_virtual_mic:      String,
    cp_output_devices:   Vec<String>,
    cp_auto_respond:     bool,
    cp_watch_name:       String,
    cp_context_turns:    usize,

    // Co-pilot response panel
    cp_response_text:    String,
    cp_response_pending: bool,
    cp_transcript_log:   Vec<String>,

    // UI toggles
    show_secrets: bool,
}

impl AppWindow {
    pub fn new(
        _cc:       &eframe::CreationContext<'_>,
        settings:  Settings,
        cmd_tx:    Sender<AppCommand>,
        status_rx: Receiver<AppStatus>,
        stop_flag: Arc<AtomicBool>,
    ) -> Self {
        let output_devices = list_output_devices();

        // Determine default virtual mic (first match for BlackHole/VB-Cable).
        let default_vm = output_devices
            .iter()
            .find(|d| d.to_lowercase().contains("blackhole") || d.to_lowercase().contains("vb-cable") || d.to_lowercase().contains("cable"))
            .cloned()
            .unwrap_or_else(|| settings.virtual_mic_device.clone());

        let cp_tts_provider = if settings.tts_provider == "openai" {
            TtsProvider::OpenAiTts
        } else {
            TtsProvider::ElevenLabs
        };

        let cp_llm_provider = if settings.llm_provider == "openai" {
            LlmProvider::OpenAi
        } else {
            LlmProvider::Groq
        };

        Self {
            cmd_tx,
            status_rx,
            stop_flag,

            app_state:   AppState::Idle,
            active_mode: AppMode::NameAlert,
            log:         Vec::new(),

            // Name Alert
            na_watch_name:    String::new(),
            na_openai_key:    settings.openai_api_key.clone(),
            na_whisper_model: settings.whisper_model.clone(),
            na_whisper_lang:  settings.whisper_language.clone(),
            na_twilio_sid:    settings.twilio_account_sid,
            na_twilio_auth:   settings.twilio_auth_token,
            na_twilio_from:   settings.twilio_from_number,
            na_target_phone:  String::new(),

            // Co-pilot
            cp_user_name:     String::new(),
            cp_system_prompt: settings.copilot_system_prompt,

            cp_openai_key:    settings.openai_api_key,
            cp_whisper_model: settings.whisper_model,
            cp_whisper_lang:  settings.whisper_language,

            cp_llm_provider,
            cp_llm_api_key:   settings.groq_api_key,
            cp_llm_model:     settings.groq_model,
            cp_llm_base_url:  settings.llm_custom_base_url,

            cp_tts_provider,
            cp_tts_api_key:   settings.elevenlabs_api_key,
            cp_tts_voice:     settings.elevenlabs_voice_id,
            cp_tts_model:     settings.elevenlabs_model_id,

            cp_virtual_mic:    default_vm,
            cp_output_devices: output_devices,
            cp_auto_respond:   settings.copilot_auto_respond,
            cp_watch_name:     String::new(),
            cp_context_turns:  settings.context_max_turns,

            cp_response_text:    String::new(),
            cp_response_pending: false,
            cp_transcript_log:   Vec::new(),

            show_secrets: false,
        }
    }

    // ── Channel polling ───────────────────────────────────────────────────────

    fn poll_status(&mut self, ctx: &egui::Context) {
        loop {
            match self.status_rx.try_recv() {
                Ok(AppStatus::StateChanged(s)) => {
                    self.app_state = s;
                    ctx.request_repaint();
                }
                Ok(AppStatus::LogEntry(e)) => {
                    self.log.push(e);
                    if self.log.len() > 500 { self.log.drain(0..100); }
                    ctx.request_repaint();
                }
                Ok(AppStatus::TranscriptChunk(t)) => {
                    self.cp_transcript_log.push(t);
                    if self.cp_transcript_log.len() > 100 {
                        self.cp_transcript_log.drain(0..20);
                    }
                    ctx.request_repaint();
                }
                Ok(AppStatus::CoPilotResponseReady(text)) => {
                    self.cp_response_text    = text;
                    self.cp_response_pending = true;
                    ctx.request_repaint();
                }
                Ok(AppStatus::CoPilotDoneSpeaking) => {
                    self.cp_response_pending = false;
                    ctx.request_repaint();
                }
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }
    }

    // ── Validation ────────────────────────────────────────────────────────────

    fn na_can_start(&self) -> bool {
        !self.na_watch_name.trim().is_empty()
            && !self.na_openai_key.trim().is_empty()
            && !self.na_twilio_sid.trim().is_empty()
            && !self.na_twilio_auth.trim().is_empty()
            && !self.na_twilio_from.trim().is_empty()
            && !self.na_target_phone.trim().is_empty()
    }

    fn cp_can_start(&self) -> bool {
        !self.cp_user_name.trim().is_empty()
            && !self.cp_openai_key.trim().is_empty()
            && !self.cp_llm_api_key.trim().is_empty()
            && !self.cp_tts_api_key.trim().is_empty()
    }

    // ── Panels ────────────────────────────────────────────────────────────────

    fn render_header(&self, ui: &mut Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(2.0);
            ui.label(RichText::new("🎙").size(26.0).color(Palette::ACCENT));
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Meeting Name Callout Notifier")
                        .size(19.0).strong().color(Palette::TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new("Whisper · Groq · ElevenLabs · Twilio")
                        .size(11.0).color(Palette::TEXT_SECONDARY),
                );
            });
        });
        ui.add_space(10.0);
        divider(ui);
        ui.add_space(10.0);
    }

    fn render_mode_tabs(&mut self, ui: &mut Ui) {
        let running = self.app_state.is_running();

        ui.horizontal(|ui| {
            let na_selected = self.active_mode == AppMode::NameAlert;
            let cp_selected = self.active_mode == AppMode::CoPilot;

            if tab_button(ui, "🔔  Name Alert", na_selected) && !running {
                self.active_mode = AppMode::NameAlert;
            }
            ui.add_space(4.0);
            if tab_button(ui, "🤖  AI Co-pilot", cp_selected) && !running {
                self.active_mode = AppMode::CoPilot;
            }
        });

        ui.add_space(12.0);
    }

    // ── Name Alert tab ────────────────────────────────────────────────────────

    fn render_name_alert_tab(&mut self, ui: &mut Ui) {
        let running = self.app_state.is_running();

        section(ui, "🔍  Detection");
        field(ui, "Watch for name", |ui| {
            ui.add_enabled(
                !running,
                egui::TextEdit::singleline(&mut self.na_watch_name)
                    .hint_text("e.g. Gokul").desired_width(f32::INFINITY),
            );
        });

        ui.add_space(10.0);
        section(ui, "✦  OpenAI Whisper");
        field(ui, "API Key", |ui| {
            ui.add_enabled(!running,
                secret_field(&mut self.na_openai_key, "sk-…", !self.show_secrets));
        });
        field(ui, "Model", |ui| {
            ui.add_enabled(!running,
                egui::TextEdit::singleline(&mut self.na_whisper_model)
                    .hint_text("whisper-1").desired_width(f32::INFINITY));
        });
        field(ui, "Language", |ui| {
            ui.add_enabled(!running,
                egui::TextEdit::singleline(&mut self.na_whisper_lang)
                    .hint_text("en").desired_width(f32::INFINITY));
        });

        ui.add_space(10.0);
        section(ui, "📱  Twilio SMS");
        field(ui, "Account SID", |ui| {
            ui.add_enabled(!running,
                secret_field(&mut self.na_twilio_sid, "ACxxx…", !self.show_secrets));
        });
        field(ui, "Auth Token", |ui| {
            ui.add_enabled(!running,
                secret_field(&mut self.na_twilio_auth, "••••••", !self.show_secrets));
        });
        field(ui, "From Number", |ui| {
            ui.add_enabled(!running,
                egui::TextEdit::singleline(&mut self.na_twilio_from)
                    .hint_text("+12025551234").desired_width(f32::INFINITY));
        });
        field(ui, "To Number", |ui| {
            ui.add_enabled(!running,
                egui::TextEdit::singleline(&mut self.na_target_phone)
                    .hint_text("+919876543210").desired_width(f32::INFINITY));
        });

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.show_secrets, "");
            ui.label(RichText::new("Show credentials").size(12.0).color(Palette::TEXT_SECONDARY));
        });

        ui.add_space(12.0);

        // Validation hint
        if !running && !self.na_can_start() {
            ui.label(RichText::new("⚠  Fill all fields to start.").size(12.0).color(Palette::WARN));
            ui.add_space(4.0);
        }

        self.render_start_stop(ui, AppMode::NameAlert);
    }

    // ── AI Co-pilot tab ───────────────────────────────────────────────────────

    fn render_copilot_tab(&mut self, ui: &mut Ui) {
        let running = self.app_state.is_running();

        // ── Identity ──────────────────────────────────────────────────────────
        section(ui, "👤  Your Identity");
        field(ui, "Your name", |ui| {
            ui.add_enabled(!running,
                egui::TextEdit::singleline(&mut self.cp_user_name)
                    .hint_text("e.g. Gokul").desired_width(f32::INFINITY));
        });
        field(ui, "Watch for name", |ui| {
            ui.add_enabled(!running,
                egui::TextEdit::singleline(&mut self.cp_watch_name)
                    .hint_text("Same as above, or a nickname").desired_width(f32::INFINITY));
        });
        field(ui, "System prompt", |ui| {
            ui.add_enabled(!running,
                egui::TextEdit::multiline(&mut self.cp_system_prompt)
                    .hint_text("(optional — leave blank for built-in default)")
                    .desired_rows(2)
                    .desired_width(f32::INFINITY));
        });

        ui.add_space(10.0);

        // ── Whisper ───────────────────────────────────────────────────────────
        section(ui, "✦  Transcription (Whisper)");
        field(ui, "OpenAI API Key", |ui| {
            ui.add_enabled(!running,
                secret_field(&mut self.cp_openai_key, "sk-…", !self.show_secrets));
        });
        field(ui, "Model", |ui| {
            ui.add_enabled(!running,
                egui::TextEdit::singleline(&mut self.cp_whisper_model)
                    .hint_text("whisper-1").desired_width(f32::INFINITY));
        });
        field(ui, "Language", |ui| {
            ui.add_enabled(!running,
                egui::TextEdit::singleline(&mut self.cp_whisper_lang)
                    .hint_text("en").desired_width(f32::INFINITY));
        });

        ui.add_space(10.0);

        // ── LLM ───────────────────────────────────────────────────────────────
        section(ui, "🧠  Language Model");
        field(ui, "Provider", |ui| {
            ui.horizontal(|ui| {
                for p in LlmProvider::all() {
                    ui.add_enabled(
                        !running,
                        egui::RadioButton::new(self.cp_llm_provider == *p, p.display_name()),
                    );
                    if ui.interact(ui.min_rect(), ui.id().with(p.display_name()), egui::Sense::click()).clicked() && !running {
                        self.cp_llm_model   = p.default_model().to_owned();
                        self.cp_llm_provider = p.clone();
                    }
                }
            });
        });
        field(ui, "API Key", |ui| {
            ui.add_enabled(!running,
                secret_field(&mut self.cp_llm_api_key, "gsk_… / sk-…", !self.show_secrets));
        });
        field(ui, "Model", |ui| {
            ui.add_enabled(!running,
                egui::TextEdit::singleline(&mut self.cp_llm_model)
                    .hint_text(self.cp_llm_provider.default_model())
                    .desired_width(f32::INFINITY));
        });
        if matches!(self.cp_llm_provider, LlmProvider::Custom { .. }) { let _ = String::new(); } // placeholder

        ui.add_space(10.0);

        // ── TTS ───────────────────────────────────────────────────────────────
        section(ui, "🔊  Voice Synthesis (TTS)");
        field(ui, "Provider", |ui| {
            ui.horizontal(|ui| {
                for p in TtsProvider::all() {
                    let selected = self.cp_tts_provider == *p;
                    if ui.add_enabled(!running, egui::RadioButton::new(selected, p.display_name())).clicked() && !running {
                        self.cp_tts_provider = p.clone();
                        // Set model defaults
                        if *p == TtsProvider::OpenAiTts && self.cp_tts_model.contains("eleven") {
                            self.cp_tts_model = "tts-1".to_owned();
                            self.cp_tts_voice = "nova".to_owned();
                        }
                    }
                }
            });
        });
        field(ui, "API Key", |ui| {
            ui.add_enabled(!running,
                secret_field(&mut self.cp_tts_api_key, "API key for chosen provider", !self.show_secrets));
        });

        let (voice_label, voice_hint, model_hint) = match self.cp_tts_provider {
            TtsProvider::ElevenLabs => ("Voice ID", "Your cloned voice ID from ElevenLabs", "eleven_multilingual_v2"),
            TtsProvider::OpenAiTts  => ("Voice",    "alloy / echo / fable / onyx / nova / shimmer", "tts-1"),
        };
        field(ui, voice_label, |ui| {
            ui.add_enabled(!running,
                egui::TextEdit::singleline(&mut self.cp_tts_voice)
                    .hint_text(voice_hint).desired_width(f32::INFINITY));
        });
        field(ui, "Model", |ui| {
            ui.add_enabled(!running,
                egui::TextEdit::singleline(&mut self.cp_tts_model)
                    .hint_text(model_hint).desired_width(f32::INFINITY));
        });

        ui.add_space(10.0);

        // ── Virtual mic ───────────────────────────────────────────────────────
        section(ui, "🎤  Virtual Microphone Output");
        field(ui, "Output device", |ui| {
            egui::ComboBox::from_id_source("vm_device")
                .selected_text(if self.cp_virtual_mic.is_empty() { "System default" } else { &self.cp_virtual_mic })
                .width(300.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.cp_virtual_mic, String::new(), "System default speakers");
                    for dev in &self.cp_output_devices.clone() {
                        ui.selectable_value(&mut self.cp_virtual_mic, dev.clone(), dev);
                    }
                });
            if ui.small_button("↻").on_hover_text("Refresh device list").clicked() {
                self.cp_output_devices = list_output_devices();
            }
        });
        ui.label(
            RichText::new("  ℹ Install BlackHole (macOS) or VB-Cable (Windows) then select it here.\n  Set that same device as your mic input in Zoom / Teams / Meet.")
                .size(11.0).color(Palette::TEXT_MUTED),
        );

        ui.add_space(10.0);

        // ── Behaviour ─────────────────────────────────────────────────────────
        section(ui, "⚙  Co-pilot Behaviour");
        ui.horizontal(|ui| {
            ui.add_enabled(!running, egui::Checkbox::new(&mut self.cp_auto_respond, ""));
            ui.label(RichText::new("Auto-generate response when my name is mentioned").size(13.0).color(Palette::TEXT_SECONDARY));
        });
        ui.add_space(2.0);

        ui.horizontal(|ui| {
            ui.label(RichText::new("Context window:").size(13.0).color(Palette::TEXT_SECONDARY));
            ui.add_enabled(
                !running,
                egui::DragValue::new(&mut self.cp_context_turns).range(5..=100).suffix(" turns"),
            );
        });

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.show_secrets, "");
            ui.label(RichText::new("Show credentials").size(12.0).color(Palette::TEXT_SECONDARY));
        });

        ui.add_space(12.0);

        if !running && !self.cp_can_start() {
            ui.label(RichText::new("⚠  Your name, OpenAI key, LLM key, and TTS key are required.").size(12.0).color(Palette::WARN));
            ui.add_space(4.0);
        }

        self.render_start_stop(ui, AppMode::CoPilot);

        // ── Response panel ────────────────────────────────────────────────────
        if running || self.cp_response_pending {
            ui.add_space(16.0);
            self.render_response_panel(ui);
        }

        // ── Transcript log ────────────────────────────────────────────────────
        if !self.cp_transcript_log.is_empty() {
            ui.add_space(12.0);
            self.render_transcript_panel(ui);
        }
    }

    fn render_response_panel(&mut self, ui: &mut Ui) {
        section(ui, "💬  AI Response");

        let border_color = if self.cp_response_pending { Palette::ACCENT } else { Palette::BORDER };

        Frame::none()
            .fill(Palette::BG_DARKEST)
            .rounding(Rounding::same(8.0))
            .inner_margin(Margin::same(12.0))
            .stroke(Stroke::new(1.5, border_color))
            .show(ui, |ui| {
                if self.cp_response_text.is_empty() {
                    ui.label(
                        RichText::new("Response will appear here when your name is detected …")
                            .color(Palette::TEXT_MUTED).size(13.0),
                    );
                } else {
                    // Editable response — user can tweak before speaking.
                    ui.add(
                        egui::TextEdit::multiline(&mut self.cp_response_text)
                            .desired_rows(4)
                            .desired_width(f32::INFINITY)
                            .font(egui::TextStyle::Body),
                    );

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        // Speak button (AI voice → virtual mic)
                        let speak_btn = styled_btn(
                            "🔊  Speak via virtual mic",
                            Palette::ACCENT_DARK,
                            Palette::ACCENT,
                        );
                        if ui.add(speak_btn).clicked() {
                            let _ = self.cmd_tx.send(AppCommand::SpeakResponse(
                                self.cp_response_text.trim().to_owned(),
                            ));
                        }

                        ui.add_space(6.0);

                        // Generate button
                        let regen_btn = styled_btn("↻  Regenerate", Palette::BG_PANEL, Palette::BORDER);
                        if ui.add(regen_btn).clicked() {
                            self.cp_response_text.clear();
                            let _ = self.cmd_tx.send(AppCommand::GenerateResponse);
                        }

                        ui.add_space(6.0);

                        // Copy to clipboard button
                        let copy_btn = styled_btn("📋  Copy", Palette::BG_PANEL, Palette::BORDER);
                        if ui.add(copy_btn).clicked() {
                            if let Ok(mut cb) = arboard::Clipboard::new() {
                                let _ = cb.set_text(self.cp_response_text.trim().to_owned());
                            }
                        }

                        ui.add_space(6.0);

                        // Dismiss button
                        let dismiss_btn = styled_btn("✕  Dismiss", Palette::BG_PANEL, Palette::ERROR);
                        if ui.add(dismiss_btn).clicked() {
                            self.cp_response_text.clear();
                            self.cp_response_pending = false;
                            let _ = self.cmd_tx.send(AppCommand::DismissResponse);
                        }
                    });

                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Or read it aloud yourself — the text above is editable.")
                            .size(11.0).color(Palette::TEXT_MUTED),
                    );
                }
            });

        // Manual generate button when response is empty
        if self.cp_response_text.is_empty() && self.app_state.is_running() {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.add(styled_btn("🧠  Generate Response Now", Palette::BG_PANEL, Palette::ACCENT)).clicked() {
                    let _ = self.cmd_tx.send(AppCommand::GenerateResponse);
                }
                ui.add_space(6.0);
                if ui.add(styled_btn("🗑  Clear Context", Palette::BG_PANEL, Palette::WARN)).clicked() {
                    self.cp_transcript_log.clear();
                    let _ = self.cmd_tx.send(AppCommand::ClearContext);
                }
            });
        }
    }

    fn render_transcript_panel(&self, ui: &mut Ui) {
        section(ui, "📝  Live Transcript");
        Frame::none()
            .fill(Palette::BG_DARKEST)
            .rounding(Rounding::same(8.0))
            .inner_margin(Margin::same(8.0))
            .stroke(Stroke::new(1.0, Palette::BORDER))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .max_height(120.0)
                    .stick_to_bottom(true)
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        for line in &self.cp_transcript_log {
                            ui.label(
                                RichText::new(format!("▸ {}", line))
                                    .size(12.0).color(Palette::TEXT_SECONDARY).monospace(),
                            );
                        }
                    });
            });
    }

    fn render_start_stop(&mut self, ui: &mut Ui, mode: AppMode) {
        let running = self.app_state.is_running();
        let can_start = match mode {
            AppMode::NameAlert => self.na_can_start(),
            AppMode::CoPilot   => self.cp_can_start(),
        };

        ui.horizontal(|ui| {
            // Start
            let start_label = match mode {
                AppMode::NameAlert => "▶  Start Monitoring",
                AppMode::CoPilot   => "▶  Start Co-pilot",
            };
            let start_enabled = !running && can_start;
            let start_fill    = if start_enabled { Palette::ACCENT_DARK } else { Palette::BG_PANEL };
            let start_stroke  = if start_enabled { Palette::ACCENT } else { Palette::BORDER };

            let start_btn = egui::Button::new(
                RichText::new(start_label).size(14.0).strong()
                    .color(if start_enabled { Color32::WHITE } else { Palette::TEXT_MUTED }),
            )
            .min_size(vec2(190.0, 38.0))
            .rounding(Rounding::same(8.0))
            .fill(start_fill)
            .stroke(Stroke::new(1.0, start_stroke));

            if ui.add_enabled(start_enabled, start_btn).clicked() {
                match mode {
                    AppMode::NameAlert => {
                        let _ = self.cmd_tx.send(AppCommand::Start(MonitorConfig {
                            watch_name:          self.na_watch_name.trim().to_owned(),
                            openai_api_key:      self.na_openai_key.trim().to_owned(),
                            whisper_model:       self.na_whisper_model.trim().to_owned(),
                            whisper_language:    self.na_whisper_lang.trim().to_owned(),
                            twilio_account_sid:  self.na_twilio_sid.trim().to_owned(),
                            twilio_auth_token:   self.na_twilio_auth.trim().to_owned(),
                            twilio_from_number:  self.na_twilio_from.trim().to_owned(),
                            target_phone_number: self.na_target_phone.trim().to_owned(),
                        }));
                    }
                    AppMode::CoPilot => {
                        let watch = if self.cp_watch_name.trim().is_empty() {
                            self.cp_user_name.trim().to_owned()
                        } else {
                            self.cp_watch_name.trim().to_owned()
                        };
                        let _ = self.cmd_tx.send(AppCommand::StartCoPilot(CoPilotConfig {
                            user_name:    self.cp_user_name.trim().to_owned(),
                            system_prompt: self.cp_system_prompt.trim().to_owned(),
                            openai_api_key:   self.cp_openai_key.trim().to_owned(),
                            whisper_model:    self.cp_whisper_model.trim().to_owned(),
                            whisper_language: self.cp_whisper_lang.trim().to_owned(),
                            llm_provider:  self.cp_llm_provider.clone(),
                            llm_api_key:   self.cp_llm_api_key.trim().to_owned(),
                            llm_model:     self.cp_llm_model.trim().to_owned(),
                            llm_base_url:  self.cp_llm_base_url.trim().to_owned(),
                            tts_provider:  self.cp_tts_provider.clone(),
                            tts_api_key:   self.cp_tts_api_key.trim().to_owned(),
                            tts_voice:     self.cp_tts_voice.trim().to_owned(),
                            tts_model:     self.cp_tts_model.trim().to_owned(),
                            virtual_mic_device:   self.cp_virtual_mic.clone(),
                            auto_respond_on_name: self.cp_auto_respond,
                            watch_name:           watch,
                            context_max_turns:    self.cp_context_turns,
                            record_seconds: 5,
                            sample_rate:    16_000,
                            channels:       1,
                        }));
                    }
                }
                self.active_mode = mode;
            }

            ui.add_space(8.0);

            // Stop
            let stop_btn = egui::Button::new(
                RichText::new("⏹  Stop").size(14.0)
                    .color(if running { Palette::ERROR } else { Palette::TEXT_MUTED }),
            )
            .min_size(vec2(100.0, 38.0))
            .rounding(Rounding::same(8.0))
            .fill(Palette::BG_PANEL)
            .stroke(Stroke::new(1.0, if running { Palette::ERROR } else { Palette::BORDER }));

            if ui.add_enabled(running, stop_btn).clicked() {
                self.stop_flag.store(true, Ordering::SeqCst);
                let _ = self.cmd_tx.send(AppCommand::Stop);
            }
        });
    }

    fn render_status_bar(&self, ui: &mut Ui) {
        ui.add_space(8.0);
        let (dot, label_color) = match &self.app_state {
            AppState::Idle     => (Palette::INFO,    Palette::TEXT_SECONDARY),
            AppState::Error(_) => (Palette::ERROR,   Palette::ERROR),
            _                  => (Palette::SUCCESS,  Palette::SUCCESS),
        };

        Frame::none()
            .fill(Palette::BG_DARKEST)
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(12.0, 7.0))
            .stroke(Stroke::new(1.0, Palette::BORDER))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.painter().circle_filled(
                        ui.cursor().center_top() + vec2(6.0, 8.0), 5.0, dot,
                    );
                    ui.add_space(14.0);
                    ui.label(
                        RichText::new(self.app_state.label()).size(13.0).color(label_color),
                    );
                });
            });
    }

    fn render_log_panel(&self, ui: &mut Ui) {
        ui.add_space(12.0);
        section(ui, "📋  Activity Log");
        Frame::none()
            .fill(Palette::BG_DARKEST)
            .rounding(Rounding::same(8.0))
            .inner_margin(Margin::same(8.0))
            .stroke(Stroke::new(1.0, Palette::BORDER))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .max_height(180.0)
                    .stick_to_bottom(true)
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        if self.log.is_empty() {
                            ui.label(
                                RichText::new("No activity yet.")
                                    .color(Palette::TEXT_MUTED).size(12.0),
                            );
                        } else {
                            for entry in &self.log {
                                let (prefix, color) = match entry.level {
                                    LogLevel::Info    => ("ℹ", Palette::TEXT_SECONDARY),
                                    LogLevel::Success => ("✓", Palette::SUCCESS),
                                    LogLevel::Warn    => ("⚠", Palette::WARN),
                                    LogLevel::Error   => ("✕", Palette::ERROR),
                                };
                                ui.label(
                                    RichText::new(format!("{} {}", prefix, entry.message))
                                        .size(12.0).color(color).monospace(),
                                );
                            }
                        }
                    });
            });
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// eframe::App
// ─────────────────────────────────────────────────────────────────────────────

impl eframe::App for AppWindow {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_status(ctx);

        if self.app_state.is_running() {
            ctx.request_repaint_after(std::time::Duration::from_millis(400));
        }

        egui::CentralPanel::default()
            .frame(Frame::none().fill(Palette::BG_DARK))
            .show(ctx, |ui| {
                ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                    Frame::none()
                        .inner_margin(Margin::symmetric(20.0, 16.0))
                        .show(ui, |ui| {
                            self.render_header(ui);
                            self.render_mode_tabs(ui);

                            match self.active_mode.clone() {
                                AppMode::NameAlert => self.render_name_alert_tab(ui),
                                AppMode::CoPilot   => self.render_copilot_tab(ui),
                            }

                            self.render_status_bar(ui);
                            self.render_log_panel(ui);
                        });
                });
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.stop_flag.store(true, Ordering::SeqCst);
        let _ = self.cmd_tx.send(AppCommand::Stop);
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// UI helpers
// ─────────────────────────────────────────────────────────────────────────────

fn section(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).size(13.0).strong().color(Palette::TEXT_SECONDARY));
    ui.add_space(4.0);
}

fn divider(ui: &mut Ui) {
    let rect = ui.available_rect_before_wrap();
    ui.painter().hline(rect.x_range(), ui.cursor().top(), Stroke::new(1.0, Palette::BORDER));
}

fn field(ui: &mut Ui, label: &str, widget: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        ui.add_sized(
            [130.0, 20.0],
            egui::Label::new(RichText::new(label).size(13.0).color(Palette::TEXT_SECONDARY)),
        );
        widget(ui);
    });
    ui.add_space(2.0);
}

fn secret_field<'a>(buf: &'a mut String, hint: &str, password: bool) -> egui::TextEdit<'a> {
    egui::TextEdit::singleline(buf)
        .hint_text(hint)
        .password(password)
        .desired_width(f32::INFINITY)
}

fn tab_button(ui: &mut Ui, label: &str, selected: bool) -> bool {
    let btn = egui::Button::new(
        RichText::new(label)
            .size(13.5)
            .color(if selected { Color32::WHITE } else { Palette::TEXT_SECONDARY }),
    )
    .min_size(vec2(140.0, 32.0))
    .rounding(Rounding::same(6.0))
    .fill(if selected { Palette::ACCENT_DARK } else { Palette::BG_PANEL })
    .stroke(Stroke::new(1.0, if selected { Palette::ACCENT } else { Palette::BORDER }));

    ui.add(btn).clicked()
}

fn styled_btn(label: &str, fill: Color32, stroke_color: Color32) -> egui::Button<'static> {
    egui::Button::new(RichText::new(label).size(13.0).color(Color32::WHITE))
        .min_size(vec2(0.0, 30.0))
        .rounding(Rounding::same(6.0))
        .fill(fill)
        .stroke(Stroke::new(1.0, stroke_color))
}
