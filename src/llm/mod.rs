//! LLM chat-completion sub-system.
//!
//! Exposes:
//! - [`LlmService`]       — async trait all providers implement.
//! - [`OpenAiCompatLlm`]  — one struct covering Groq, OpenAI, Ollama, etc.
//! - [`LlmProvider`]      — user-facing enum + factory.

pub mod openai_compat;
pub mod provider;
mod service;

pub use openai_compat::OpenAiCompatLlm;
pub use provider::LlmProvider;
pub use service::LlmService;
