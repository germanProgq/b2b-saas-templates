use super::types::*;
use crate::{
    common::errors::{AppError, AppResult},
    state::AppState,
};
use axum::http::StatusCode;
use reqwest::multipart;
use serde_json::{json, Value};

pub async fn generate_text(
    state: &AppState,
    input: GenerateTextInput,
    model: &str,
) -> AppResult<TextResult> {
    match state.config.ai_provider.as_str() {
        "openai" => openai_generate_text(state, input, model).await,
        "anthropic" => anthropic_generate_text(state, input, model).await,
        "mock" => Ok(mock_text(input.prompt, model)),
        other => Err(AppError::bad_request(
            "unsupported_ai_provider",
            format!("Unsupported AI_PROVIDER {other}"),
        )),
    }
}

pub async fn embed(state: &AppState, input: EmbedInput, model: &str) -> AppResult<EmbedResult> {
    match state.config.ai_provider.as_str() {
        "openai" => openai_embed(state, input, model).await,
        "mock" => Ok(mock_embeddings(input.input.len(), model)),
        "anthropic" => Err(AppError::new(
            StatusCode::NOT_IMPLEMENTED,
            "provider_feature_unavailable",
            "Anthropic embedding support is not wired in this template",
        )),
        other => Err(AppError::bad_request(
            "unsupported_ai_provider",
            format!("Unsupported AI_PROVIDER {other}"),
        )),
    }
}

pub async fn transcribe(
    state: &AppState,
    input: TranscribeInput,
    model: &str,
) -> AppResult<TranscribeResult> {
    match state.config.ai_provider.as_str() {
        "openai" => openai_transcribe(state, input, model).await,
        "mock" => Ok(TranscribeResult {
            provider: "mock".to_string(),
            model: model.to_string(),
            text: "Mock transcription. Configure AI_PROVIDER=openai for real transcription."
                .to_string(),
            usage: AiUsage::default(),
            latency_ms: 0,
        }),
        "anthropic" => Err(AppError::new(
            StatusCode::NOT_IMPLEMENTED,
            "provider_feature_unavailable",
            "Anthropic transcription support is not wired in this template",
        )),
        other => Err(AppError::bad_request(
            "unsupported_ai_provider",
            format!("Unsupported AI_PROVIDER {other}"),
        )),
    }
}

async fn openai_generate_text(
    state: &AppState,
    input: GenerateTextInput,
    model: &str,
) -> AppResult<TextResult> {
    let api_key = state
        .config
        .openai_api_key
        .as_ref()
        .ok_or_else(|| missing_key("OPENAI_API_KEY"))?;
    let mut body = json!({
        "model": model,
        "input": input.prompt,
    });

    if let Some(system_prompt) = input.system_prompt {
        body["instructions"] = json!(system_prompt);
    }
    if let Some(temperature) = input.temperature {
        body["temperature"] = json!(temperature);
    }

    let value: Value = state
        .http
        .post("https://api.openai.com/v1/responses")
        .bearer_auth(api_key)
        .json(&body)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let text = extract_openai_text(&value).ok_or_else(|| {
        AppError::new(
            StatusCode::BAD_GATEWAY,
            "empty_ai_response",
            "OpenAI response did not include output text",
        )
    })?;

    Ok(TextResult {
        provider: "openai".to_string(),
        model: value
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or(model)
            .to_string(),
        text,
        usage: openai_usage(&value),
        latency_ms: 0,
    })
}

async fn anthropic_generate_text(
    state: &AppState,
    input: GenerateTextInput,
    model: &str,
) -> AppResult<TextResult> {
    let api_key = state
        .config
        .anthropic_api_key
        .as_ref()
        .ok_or_else(|| missing_key("ANTHROPIC_API_KEY"))?;
    let mut body = json!({
        "model": model,
        "max_tokens": 1024,
        "messages": [{ "role": "user", "content": input.prompt }]
    });

    if let Some(system_prompt) = input.system_prompt {
        body["system"] = json!(system_prompt);
    }
    if let Some(temperature) = input.temperature {
        body["temperature"] = json!(temperature);
    }

    let value: Value = state
        .http
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", api_key)
        .header("anthropic-version", "2023-06-01")
        .json(&body)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let text = value
        .get("content")
        .and_then(Value::as_array)
        .and_then(|content| {
            content
                .iter()
                .find(|item| item.get("type").and_then(Value::as_str) == Some("text"))
        })
        .and_then(|item| item.get("text"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();

    Ok(TextResult {
        provider: "anthropic".to_string(),
        model: value
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or(model)
            .to_string(),
        text,
        usage: anthropic_usage(&value),
        latency_ms: 0,
    })
}

async fn openai_embed(state: &AppState, input: EmbedInput, model: &str) -> AppResult<EmbedResult> {
    let api_key = state
        .config
        .openai_api_key
        .as_ref()
        .ok_or_else(|| missing_key("OPENAI_API_KEY"))?;
    let value: Value = state
        .http
        .post("https://api.openai.com/v1/embeddings")
        .bearer_auth(api_key)
        .json(&json!({
            "model": model,
            "input": input.input
        }))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let embeddings = value
        .get("data")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|item| {
                    item.get("embedding")
                        .and_then(Value::as_array)
                        .map(|embedding| {
                            embedding
                                .iter()
                                .filter_map(|number| number.as_f64().map(|value| value as f32))
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default()
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    Ok(EmbedResult {
        provider: "openai".to_string(),
        model: value
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or(model)
            .to_string(),
        embeddings,
        usage: openai_usage(&value),
        latency_ms: 0,
    })
}

async fn openai_transcribe(
    state: &AppState,
    input: TranscribeInput,
    model: &str,
) -> AppResult<TranscribeResult> {
    let api_key = state
        .config
        .openai_api_key
        .as_ref()
        .ok_or_else(|| missing_key("OPENAI_API_KEY"))?;
    let file_part = multipart::Part::bytes(input.bytes)
        .file_name(input.filename)
        .mime_str(&input.mime_type)
        .map_err(|_| AppError::bad_request("invalid_mime_type", "Invalid file MIME type"))?;
    let form = multipart::Form::new()
        .text("model", model.to_string())
        .part("file", file_part);
    let value: Value = state
        .http
        .post("https://api.openai.com/v1/audio/transcriptions")
        .bearer_auth(api_key)
        .multipart(form)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    Ok(TranscribeResult {
        provider: "openai".to_string(),
        model: model.to_string(),
        text: value
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        usage: openai_usage(&value),
        latency_ms: 0,
    })
}

fn mock_text(prompt: String, model: &str) -> TextResult {
    let text = if prompt.trim_start().starts_with('{')
        || prompt.contains("Return only valid JSON")
        || prompt.contains("Return JSON")
    {
        json!({ "mock": true, "text": "Configure AI_PROVIDER for real output." }).to_string()
    } else {
        format!("Mock AI response for prompt: {prompt}")
    };
    let input_tokens = prompt.split_whitespace().count() as i32;
    let output_tokens = text.split_whitespace().count() as i32;
    let total_tokens = input_tokens + output_tokens;

    TextResult {
        provider: "mock".to_string(),
        model: model.to_string(),
        text,
        usage: AiUsage {
            input_tokens,
            output_tokens,
            total_tokens,
            cost_usd: 0.0,
        },
        latency_ms: 0,
    }
}

fn mock_embeddings(count: usize, model: &str) -> EmbedResult {
    EmbedResult {
        provider: "mock".to_string(),
        model: model.to_string(),
        embeddings: vec![vec![0.0, 0.1, 0.2, 0.3]; count],
        usage: AiUsage {
            input_tokens: count as i32,
            output_tokens: 0,
            total_tokens: count as i32,
            cost_usd: 0.0,
        },
        latency_ms: 0,
    }
}

fn openai_usage(value: &Value) -> AiUsage {
    let usage = value.get("usage").unwrap_or(&Value::Null);
    let input_tokens = usage
        .get("input_tokens")
        .or_else(|| usage.get("prompt_tokens"))
        .and_then(Value::as_i64)
        .unwrap_or_default() as i32;
    let output_tokens = usage
        .get("output_tokens")
        .or_else(|| usage.get("completion_tokens"))
        .and_then(Value::as_i64)
        .unwrap_or_default() as i32;
    let total_tokens = usage
        .get("total_tokens")
        .and_then(Value::as_i64)
        .unwrap_or((input_tokens + output_tokens) as i64) as i32;

    AiUsage {
        input_tokens,
        output_tokens,
        total_tokens,
        cost_usd: 0.0,
    }
}

fn anthropic_usage(value: &Value) -> AiUsage {
    let usage = value.get("usage").unwrap_or(&Value::Null);
    let input_tokens = usage
        .get("input_tokens")
        .and_then(Value::as_i64)
        .unwrap_or_default() as i32;
    let output_tokens = usage
        .get("output_tokens")
        .and_then(Value::as_i64)
        .unwrap_or_default() as i32;

    AiUsage {
        input_tokens,
        output_tokens,
        total_tokens: input_tokens + output_tokens,
        cost_usd: 0.0,
    }
}

fn extract_openai_text(value: &Value) -> Option<String> {
    if let Some(output_text) = value.get("output_text").and_then(Value::as_str) {
        return Some(output_text.to_string());
    }

    value
        .get("output")
        .and_then(Value::as_array)?
        .iter()
        .flat_map(|item| {
            item.get("content")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        })
        .find(|content| content.get("type").and_then(Value::as_str) == Some("output_text"))
        .and_then(|content| content.get("text"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn missing_key(key: &'static str) -> AppError {
    AppError::bad_request("missing_provider_key", format!("{key} is required"))
}
