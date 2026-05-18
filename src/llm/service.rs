//! Abstract interface for LLM chat-completion services.

use async_trait::async_trait;
use crate::context::ChatMessage;
use crate::error::LlmError;

// ─────────────────────────────────────────────────────────────────────────────
// LlmService trait
// ─────────────────────────────────────────────────────────────────────────────

/// A service that generates a text reply given a conversation history.
#[async_trait]
pub trait LlmService: Send + Sync {
    /// Send `messages` to the LLM and return the assistant's reply.
    async fn complete(&self, messages: &[ChatMessage]) -> Result<String, LlmError>;
}
