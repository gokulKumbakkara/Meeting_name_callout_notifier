//! Conversation context manager.
//!
//! Maintains a rolling window of [`ConversationTurn`]s and exposes them as
//! a [`Vec<ChatMessage>`] ready for LLM APIs.  Thread-safe via interior
//! `Arc<Mutex<>>` so the recording loop and UI can both safely read/write.

use crate::context::types::{ChatMessage, ConversationTurn, Role};

// ─────────────────────────────────────────────────────────────────────────────
// ConversationContext
// ─────────────────────────────────────────────────────────────────────────────

/// Rolling conversation history with a configurable maximum turn count.
///
/// When the window is full the oldest *non-system* turn is dropped.
#[derive(Debug, Clone)]
pub struct ConversationContext {
    turns:     Vec<ConversationTurn>,
    max_turns: usize,
    /// Persistent system prompt injected as the first message.
    system_prompt: Option<String>,
}

impl ConversationContext {
    /// Create a new context.
    ///
    /// - `max_turns`     — maximum number of non-system turns to keep.
    /// - `system_prompt` — optional persona / instruction injected at position 0.
    pub fn new(max_turns: usize, system_prompt: Option<String>) -> Self {
        Self {
            turns: Vec::with_capacity(max_turns + 1),
            max_turns,
            system_prompt,
        }
    }

    /// Add a user utterance (from the Whisper transcript).
    pub fn add_user(&mut self, content: impl Into<String>) {
        self.push(ConversationTurn::new(Role::User, content));
    }

    /// Record an assistant (AI) response that was spoken.
    pub fn add_assistant(&mut self, content: impl Into<String>) {
        self.push(ConversationTurn::new(Role::Assistant, content));
    }

    /// Number of non-system turns currently held.
    pub fn len(&self) -> usize {
        self.turns.len()
    }

    pub fn is_empty(&self) -> bool {
        self.turns.is_empty()
    }

    /// Clear all non-system turns (keeps the system prompt).
    pub fn clear(&mut self) {
        self.turns.clear();
    }

    /// Build the ordered [`ChatMessage`] slice ready for an LLM API call.
    ///
    /// If a system prompt is set it is prepended as `role: "system"`.
    pub fn to_messages(&self) -> Vec<ChatMessage> {
        let mut msgs = Vec::with_capacity(self.turns.len() + 1);

        if let Some(ref prompt) = self.system_prompt {
            msgs.push(ChatMessage {
                role:    "system".into(),
                content: prompt.clone(),
            });
        }

        msgs.extend(self.turns.iter().map(ChatMessage::from));
        msgs
    }

    /// Update the system prompt (takes effect on the next [`to_messages`] call).
    pub fn set_system_prompt(&mut self, prompt: impl Into<String>) {
        self.system_prompt = Some(prompt.into());
    }

    /// Return the last N user utterances concatenated for display purposes.
    pub fn recent_transcript(&self, n: usize) -> String {
        self.turns
            .iter()
            .filter(|t| t.role == Role::User)
            .rev()
            .take(n)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|t| t.content.as_str())
            .collect::<Vec<_>>()
            .join(" … ")
    }

    // ── Private ───────────────────────────────────────────────────────────────

    fn push(&mut self, turn: ConversationTurn) {
        // Evict oldest non-system turn when at capacity.
        if self.turns.len() >= self.max_turns {
            self.turns.remove(0);
        }
        self.turns.push(turn);
    }
}
