//! Application orchestration layer.

pub mod controller;
pub mod state;

pub use controller::{run, AppController};
pub use state::{
    AppCommand, AppMode, AppState, AppStatus,
    CoPilotConfig, LogEntry, LogLevel, MonitorConfig,
};
