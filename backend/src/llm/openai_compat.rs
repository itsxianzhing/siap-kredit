use async_trait::async_trait;
use serde_json::{json, Value};

use crate::config::Config;

use super::anthropic::final_text;
use super::{
    http_client, tool_error_payload, ChatTurn, ImageInput, LlmClient, ToolDef, ToolExecutor,
    MAX_TOOL_STEPS,
};

/// OpenAI-compatible Chat Completions implementation (OpenAI, Gemini's
/// OpenAI-compatible endpoint, local servers, etc.).
pub struct OpenAiCompatClient {
    http: reqwest::Client,
    api_key: String,
    model: String,
    endpoint: String,
}

impl OpenAiCompatClient {
    pub fn new(cfg: &Config) -> anyhow::Result<Self> {
        let endpoint = format!("{}/chat/completions", cfg.llm_base_url.trim_end_matches('/'));
        Ok(Self {
            http: http_client()?,
            api_key: cfg.llm_api_key.clone(),
            model: cfg.llm_model.clone(),
            endpoint,
        })
    }

    async fn post(&self, body: &Value) -> anyhow::Result<Value> {
        tracing::debug!(target: "llm::openai_compat", request = %body, "LLM request");
        let response = self
            .http
            .post(&self.endpoint)
            .header("authorization", format!("Bearer {}", self.api_key))
            .header("content-type", "application/json")
            .json(body)
            .send()
            .await?;
        let status = response.status();
        let text = response.text().await?;
        tracing::debug!(target: "llm::openai_compat", status = %status, response = %text, "LLM response");
        if !status.is_success() {
            anyhow::bail!("OpenAI-compatible API error {status}: {text}");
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
    let mut parts: Vec<Value> = vec![json!({ "type": "text", "text": turn.text })];
    parts.extend(turn.images.iter().map(image_part));
    json!({ "role": "user", "content": parts })
}

fn image_part(image: &ImageInput) -> Value {
    json!({
        "type": "image_url",
        "image_url": { "url": format!("data:{};base64,{}", image.media_type, image.data_base64) }
    })
}

fn parse_arguments(arguments: &Value) -> Value {
    match arguments {
        Value::String(text) => serde_json::from_str(text).unwrap_or_else(|_| json!({})),
        other => other.clone(),
    }
}

#[async_trait]
impl LlmClient for OpenAiCompatClient {
    async fn chat_with_tools(
        &self,
        system: &str,
        turns: &[ChatTurn],
        tools: &[ToolDef],
        executor: &dyn ToolExecutor,
    ) -> anyhow::Result<String> {
        let mut messages: Vec<Value> = vec![json!({ "role": "system", "content": system })];
        messages.extend(turns.iter().map(turn_to_message));
        let tool_defs: Vec<Value> = tools
            .iter()
            .map(|tool| {
                json!({
                    "type": "function",
                    "function": {
                        "name": tool.name,
                        "description": tool.description,
                        "parameters": tool.input_schema
                    }
                })
            })
            .collect();

        for step in 0..MAX_TOOL_STEPS {
            let body = json!({
                "model": self.model,
                "max_tokens": 1024,
                "messages": messages,
                "tools": tool_defs,
                "tool_choice": "auto",
            });
            let response = self.post(&body).await?;
            let message = response["choices"][0]["message"].clone();
            if message.is_null() {
                anyhow::bail!("OpenAI-compatible response missing choices[0].message");
            }
            let tool_calls = message["tool_calls"].as_array().cloned().unwrap_or_default();
            let content = message["content"].as_str().unwrap_or("").to_string();

            if tool_calls.is_empty() {
                let texts = if content.trim().is_empty() { Vec::new() } else { vec![content] };
                return Ok(final_text(texts));
            }

            tracing::debug!(target: "llm::openai_compat", step, tools = tool_calls.len(), "executing tool calls");
            messages.push(json!({
                "role": "assistant",
                "content": message["content"],
                "tool_calls": tool_calls
            }));

            for call in tool_calls {
                let id = call["id"].as_str().unwrap_or_default().to_string();
                let name = call["function"]["name"].as_str().unwrap_or_default().to_string();
                let args = parse_arguments(&call["function"]["arguments"]);
                let result = match executor.execute(&name, args).await {
                    Ok(value) => value,
                    Err(err) => tool_error_payload(&name, &err),
                };
                messages.push(json!({
                    "role": "tool",
                    "tool_call_id": id,
                    "content": result.to_string()
                }));
            }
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
            "messages": [
                { "role": "system", "content": system },
                { "role": "user", "content": prompt }
            ],
            "tools": [{
                "type": "function",
                "function": {
                    "name": tool_name,
                    "description": "Kembalikan hasil terstruktur sesuai skema.",
                    "parameters": schema
                }
            }],
            "tool_choice": { "type": "function", "function": { "name": tool_name } }
        });
        let response = self.post(&body).await?;
        let tool_calls = response["choices"][0]["message"]["tool_calls"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let first = tool_calls.first().ok_or_else(|| anyhow::anyhow!("model returned no tool call"))?;
        Ok(parse_arguments(&first["function"]["arguments"]))
    }
}
