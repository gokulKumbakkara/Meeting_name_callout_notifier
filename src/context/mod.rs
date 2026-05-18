//! Conversation context sub-system.
//!
//! Exposes:
//! - [`ConversationContext`] — rolling history manager.
//! - [`ConversationTurn`] / [`Role`] — turn value types.
//! - [`ChatMessage`] — wire format for LLM APIs.

mod manager;
mod types;

pub use manager::ConversationContext;
pub use types::{ChatMessage, ConversationTurn, Role};
