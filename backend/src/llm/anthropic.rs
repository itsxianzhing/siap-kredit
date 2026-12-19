use async_trait::async_trait;
use serde_json::{json, Value};

use crate::config::Config;

use super::{
    http_client, tool_error_payload, ChatTurn, ImageInput, LlmClient, ToolDef, ToolExecutor,
    MAX_TOOL_STEPS,
};

const ANTHROPIC_URL: &str = "https://api.anthropic.com/v1/messages";
const ANTHROPIC_VERSION: &str = "2023-06-01";

/// Anthropic Messages API implementation (tool_use / tool_result blocks).
pub struct AnthropicClient {
    http: reqwest::Client,
    api_key: String,
    model: String,
}

impl AnthropicClient {
    pub fn new(cfg: &Config) -> anyhow::Result<Self> {
        Ok(Self {
            http: http_client()?,
            api_key: cfg.llm_api_key.clone(),
            model: cfg.llm_model.clone(),
        })
    }

    async fn post(&self, body: &Value) -> anyhow::Result<Value> {
        tracing::debug!(target: "llm::anthropic", request = %body, "LLM request");
        let response = self
            .http
            .post(ANTHROPIC_URL)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", ANTHROPIC_VERSION)
            .header("content-type", "application/json")
            .json(body)
            .send()
            .await?;
        let status = response.status();
        let text = response.text().await?;
        tracing::debug!(target: "llm::anthropic", status = %status, response = %text, "LLM response");
        if !status.is_success() {
            anyhow::bail!("Anthropic API error {status}: {text}");
        }
        Ok(serde_json::from_str(&text)?)
    }
}

fn turn_to_message(turn: &ChatTurn) -> Value {
    if turn.role == "assistant" {
        return json!({ "role": "assistant", "content": turn.text });
    }
    if turn.images.is_empty() {
        return json!({ "role": "user", "content": turn.text });
    }
    let mut blocks: Vec<Value> = turn.images.iter().map(image_block).collect();
    blocks.push(json!({ "type": "text", "text": turn.text }));
    json!({ "role": "user", "content": blocks })
}

fn image_block(image: &ImageInput) -> Value {
    json!({
        "type": "image",
        "source": {
            "type": "base64",
            "media_type": image.media_type,
            "data": image.data_base64
        }
    })
}

#[async_trait]
impl LlmClient for AnthropicClient {
    async fn chat_with_tools(
        &self,
        system: &str,
        turns: &[ChatTurn],
        tools: &[ToolDef],
        executor: &dyn ToolExecutor,
    ) -> anyhow::Result<String> {
        let mut messages: Vec<Value> = turns.iter().map(turn_to_message).collect();
        let tool_defs: Vec<Value> = tools
            .iter()
            .map(|tool| {
                json!({
                    "name": tool.name,
                    "description": tool.description,
                    "input_schema": tool.input_schema
                })
            })
            .collect();

        for step in 0..MAX_TOOL_STEPS {
            let body = json!({
                "model": self.model,
                "max_tokens": 1024,
                "system": system,
                "messages": messages,
                "tools": tool_defs,
            });
            let response = self.post(&body).await?;
            let content = response["content"].as_array().cloned().unwrap_or_default();
            let stop_reason = response["stop_reason"].as_str().unwrap_or("");

            let mut texts: Vec<String> = Vec::new();
            let mut tool_uses: Vec<Value> = Vec::new();
            for block in &content {
                match block["type"].as_str() {
                    Some("text") => {
                        if let Some(text) = block["text"].as_str() {
                            if !text.trim().is_empty() {
                                texts.push(text.to_string());
                            }
                        }
                    }
                    Some("tool_use") => tool_uses.push(block.clone()),
                    _ => {}
                }
            }

            if tool_uses.is_empty() || stop_reason != "tool_use" {
                return Ok(final_text(texts));
            }

            tracing::debug!(target: "llm::anthropic", step, tools = tool_uses.len(), "executing tool calls");
            messages.push(json!({ "role": "assistant", "content": content }));

            let mut results: Vec<Value> = Vec::new();
            for block in tool_uses {
                let id = block["id"].as_str().unwrap_or_default().to_string();
                let name = block["name"].as_str().unwrap_or_default().to_string();
                let args = block["input"].clone();
                let result = match executor.execute(&name, args).await {
                    Ok(value) => value,
                    Err(err) => tool_error_payload(&name, &err),
                };
                results.push(json!({
                    "type": "tool_result",
                    "tool_use_id": id,
                    "content": result.to_string()
                }));
            }
            messages.push(json!({ "role": "user", "content": results }));
        }

        anyhow::bail!("tool loop exceeded {MAX_TOOL_STEPS} steps")
    }

    async fn generate_json_raw(
        &self,
        system: &str,
        prompt: &str,
        tool_name: &str,
        schema: Value,
    ) -> anyhow::Result<Value> {
        let body = json!({
            "model": self.model,
            "max_tokens": 4096,
            "system": system,
            "messages": [{ "role": "user", "content": prompt }],
            "tools": [{
                "name": tool_name,
                "description": "Kembalikan hasil terstruktur sesuai skema.",
                "input_schema": schema
            }],
            "tool_choice": { "type": "tool", "name": tool_name }
        });
        let response = self.post(&body).await?;
        let content = response["content"].as_array().cloned().unwrap_or_default();
        for block in content {
            if block["type"] == "tool_use" {
                return Ok(block["input"].clone());
            }
        }
        anyhow::bail!("Anthropic response did not contain a tool_use block")
    }
}

pub(crate) fn final_text(texts: Vec<String>) -> String {
    if texts.is_empty() {
        "Maaf, boleh diulang? Saya belum menangkap maksudnya.".to_string()
    } else {
        texts.join("\n\n")
    }
}
