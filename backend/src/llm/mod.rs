//! Small, isolated LLM layer.
//!
//! - `chat_with_tools`: runs a tool-calling loop (max 6 steps) and returns the
//!   final assistant text. Tools are executed in Rust against Postgres.
//! - `generate_json_raw` + [`generate_json`]: forced single tool call whose
//!   input schema comes from `schemars`, deserialized into `T`.
//!
//! Every request uses a 25 second timeout. Raw request/response JSON is logged
//! at DEBUG level (`RUST_LOG=siapkredit=debug`).

pub mod anthropic;
pub mod openai_compat;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use crate::config::Config;

pub const MAX_TOOL_STEPS: usize = 6;
pub const LLM_TIMEOUT: Duration = Duration::from_secs(25);

#[derive(Debug, Clone)]
pub struct ToolDef {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

impl ToolDef {
    pub fn new(name: &str, description: &str, input_schema: Value) -> Self {
        Self { name: name.to_string(), description: description.to_string(), input_schema }
    }
}

#[derive(Debug, Clone)]
pub struct ImageInput {
    pub media_type: String,
    pub data_base64: String,
}

#[derive(Debug, Clone)]
pub struct ChatTurn {
    /// "user" or "assistant".
    pub role: String,
    pub text: String,
    pub images: Vec<ImageInput>,
}

impl ChatTurn {
    pub fn user(text: impl Into<String>) -> Self {
        Self { role: "user".into(), text: text.into(), images: Vec::new() }
    }

    pub fn user_with_image(text: impl Into<String>, image: ImageInput) -> Self {
        Self { role: "user".into(), text: text.into(), images: vec![image] }
    }

    pub fn assistant(text: impl Into<String>) -> Self {
        Self { role: "assistant".into(), text: text.into(), images: Vec::new() }
    }
}

/// Executes a tool call against the database and returns JSON for the model.
#[async_trait]
pub trait ToolExecutor: Send + Sync {
    async fn execute(&self, name: &str, args: Value) -> anyhow::Result<Value>;
}

#[async_trait]
pub trait LlmClient: Send + Sync {
    async fn chat_with_tools(
        &self,
        system: &str,
        turns: &[ChatTurn],
        tools: &[ToolDef],
        executor: &dyn ToolExecutor,
    ) -> anyhow::Result<String>;

    /// One forced tool call. Returns the raw arguments object produced by the model.
    async fn generate_json_raw(
        &self,
        system: &str,
        prompt: &str,
        tool_name: &str,
        schema: Value,
    ) -> anyhow::Result<Value>;
}

/// Structured output helper: derives the JSON schema from `T` with schemars,
/// asks the model for one forced tool call, and deserializes it into `T`.
/// Retries once if the model returns arguments that do not parse.
pub async fn generate_json<T: JsonSchema + DeserializeOwned>(
    client: &dyn LlmClient,
    system: &str,
    prompt: &str,
) -> anyhow::Result<T> {
    let schema = serde_json::to_value(schemars::schema_for!(T))?;
    let tool_name = "structured_output";

    let first = client.generate_json_raw(system, prompt, tool_name, schema.clone()).await?;
    match serde_json::from_value::<T>(first.clone()) {
        Ok(parsed) => Ok(parsed),
        Err(first_err) => {
            tracing::warn!("generate_json: first response did not parse ({first_err}); retrying once");
            let second = client.generate_json_raw(system, prompt, tool_name, schema).await?;
            serde_json::from_value::<T>(second).map_err(|err| {
                anyhow::anyhow!("structured output failed to parse after retry: {err}")
            })
        }
    }
}

/// Picks the implementation from `LLM_PROVIDER`. Returns an error (never
/// panics) when credentials/model are missing; callers then fall back to
/// scripted content.
pub fn build_client(cfg: &Config) -> anyhow::Result<Arc<dyn LlmClient>> {
    if cfg.llm_model.trim().is_empty() {
        anyhow::bail!("LLM_MODEL is empty");
    }
    if cfg.llm_api_key.trim().is_empty() {
        anyhow::bail!("LLM_API_KEY is empty");
    }
    match cfg.llm_provider.as_str() {
        "anthropic" => Ok(Arc::new(anthropic::AnthropicClient::new(cfg)?)),
        "openai_compat" => {
            if cfg.llm_base_url.trim().is_empty() {
                anyhow::bail!("LLM_BASE_URL is required when LLM_PROVIDER=openai_compat");
            }
            Ok(Arc::new(openai_compat::OpenAiCompatClient::new(cfg)?))
        }
        other => anyhow::bail!("unsupported LLM_PROVIDER: {other}"),
    }
}

pub fn http_client() -> anyhow::Result<reqwest::Client> {
    Ok(reqwest::Client::builder().timeout(LLM_TIMEOUT).build()?)
}

/// Error payload for a failed tool call, sent back to the model so it can recover.
pub fn tool_error_payload(name: &str, err: &anyhow::Error) -> Value {
    tracing::warn!("tool {name} failed: {err:#}");
    json!({
        "error": "Alat gagal dijalankan. Jelaskan dengan sopan bahwa data belum tersimpan, lalu coba lagi.",
        "detail": format!("{err:#}")
    })
}
