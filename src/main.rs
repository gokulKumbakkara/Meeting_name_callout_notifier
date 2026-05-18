//! Meeting Name Callout Notifier — entry point.
//!
//! Initialises logging, loads configuration from the environment, creates the
//! inter-thread channels, starts the background Tokio runtime and the
//! application controller, then launches the egui/eframe GUI.

mod app;
mod audio;
mod audio_output;
mod config;
mod context;
mod detection;
mod error;
mod llm;
mod notification;
mod transcription;
mod tts;
mod ui;

use crossbeam_channel::unbounded;

use crate::config::Settings;
use crate::ui::{theme, AppWindow};

fn main() -> eframe::Result<()> {
    // ── Logging ───────────────────────────────────────────────────────────────
    // Respect RUST_LOG; fall back to the value from Settings.
    if std::env::var("RUST_LOG").is_err() {
        // Temporarily load .env to read LOG_LEVEL before the full settings load.
        let _ = dotenvy::dotenv();
        let level = std::env::var("LOG_LEVEL").unwrap_or_else(|_| "info".into());
        std::env::set_var("RUST_LOG", format!("meeting_name_callout_notifier={}", level));
    }
    env_logger::init();

    // ── Configuration ─────────────────────────────────────────────────────────
    let settings = Settings::load().unwrap_or_else(|e| {
        eprintln!("Configuration error: {e} — falling back to built-in defaults.");
        eprintln!("Credentials can be entered via the GUI at runtime.");
        // Safe fallback: all credential fields default to empty string so the
        // user can fill them in through the GUI without restarting.
        Settings::defaults()
    });

    log::info!(
        "Meeting Name Callout Notifier v{} starting",
        env!("CARGO_PKG_VERSION")
    );

    // ── Channels ──────────────────────────────────────────────────────────────
    // cmd:    UI → Controller  (user commands)
    // status: Controller → UI  (state + log updates)
    let (cmd_tx, cmd_rx)       = unbounded::<app::AppCommand>();
    let (status_tx, status_rx) = unbounded::<app::AppStatus>();

    // ── Tokio runtime ─────────────────────────────────────────────────────────
    // We build the runtime before the GUI so that `tokio::spawn` works inside
    // the controller, which runs as a task on this runtime.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .thread_name("mn-worker")
        .build()
        .expect("Failed to create Tokio runtime");

    // Spawn the controller inside the runtime.
    let stop_flag = runtime.block_on(async {
        app::run(settings.clone(), cmd_rx, status_tx)
    });

    // Keep the runtime alive for the duration of the GUI (run_native blocks).
    let _rt = runtime;

    // ── eframe / egui GUI ─────────────────────────────────────────────────────
    let native_opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Meeting Name Callout Notifier")
            .with_inner_size([680.0, 820.0])
            .with_min_inner_size([560.0, 640.0])
            .with_resizable(true),
        ..Default::default()
    };

    eframe::run_native(
        "Meeting Name Callout Notifier",
        native_opts,
        Box::new(move |cc| {
            // Apply the custom dark theme immediately.
            theme::apply_theme(&cc.egui_ctx);

            Ok(Box::new(AppWindow::new(
                cc,
                settings,
                cmd_tx,
                status_rx,
                stop_flag,
            )))
        }),
    )
}

