use super::{providers, types::*};
use crate::{
    common::errors::{AppError, AppResult},
    state::AppState,
};
use axum::http::StatusCode;
use serde_json::Value;
use std::time::Instant;

#[derive(Clone)]
pub struct AiService {
    state: AppState,
}

impl AiService {
    pub fn new(state: AppState) -> Self {
        Self { state }
    }

    pub async fn generate_text(&self, input: GenerateTextInput) -> AppResult<TextResult> {
        let started = Instant::now();
        let provider_name = self.state.config.ai_provider.clone();
        let model = input
            .model
            .clone()
            .unwrap_or_else(|| match provider_name.as_str() {
                "anthropic" => self.state.config.anthropic_model.clone(),
                "openai" => self.state.config.openai_text_model.clone(),
                _ => "mock-text".to_string(),
            });

        match providers::generate_text(&self.state, input.clone(), &model).await {
            Ok(mut result) => {
                result.latency_ms = elapsed_ms(started);
                self.record_request(
                    &input.context,
                    &result.provider,
                    &result.model,
                    &result.usage,
                    result.latency_ms,
                    "SUCCEEDED",
                    None,
                    input.metadata,
                )
                .await?;
                self.meter_tokens(&input.context, &result.usage).await?;
                Ok(result)
            }
            Err(error) => {
                self.record_request(
                    &input.context,
                    &provider_name,
                    &model,
                    &AiUsage::default(),
                    elapsed_ms(started),
                    "FAILED",
                    Some(error.message.clone()),
                    input.metadata,
                )
                .await?;
                Err(error)
            }
        }
    }

    pub async fn generate_json(&self, input: GenerateJsonInput) -> AppResult<JsonResult> {
        let schema_instruction = input
            .output_schema
            .as_ref()
            .map(|schema| format!("\nReturn JSON that matches this schema: {schema}"))
            .unwrap_or_else(|| "\nReturn only valid JSON.".to_string());
        let text = self
            .generate_text(GenerateTextInput {
                context: input.context,
                prompt: format!("{}{}", input.prompt, schema_instruction),
                system_prompt: input.system_prompt,
                model: input.model,
                temperature: input.temperature,
                metadata: input.metadata,
            })
            .await?;

        let json = serde_json::from_str::<Value>(&text.text).map_err(|_| {
            AppError::with_details(
                StatusCode::BAD_GATEWAY,
                "invalid_ai_json",
                "AI response was not valid JSON",
                serde_json::json!({ "text": text.text }),
            )
        })?;

        Ok(JsonResult {
            provider: text.provider,
            model: text.model,
            text: text.text,
            json,
            usage: text.usage,
            latency_ms: text.latency_ms,
        })
    }

    pub async fn embed(&self, input: EmbedInput) -> AppResult<EmbedResult> {
        let started = Instant::now();
        let provider_name = self.state.config.ai_provider.clone();
        let model = input
            .model
            .clone()
            .unwrap_or_else(|| match provider_name.as_str() {
                "openai" => self.state.config.openai_embedding_model.clone(),
                _ => "mock-embedding".to_string(),
            });

        match providers::embed(&self.state, input.clone(), &model).await {
            Ok(mut result) => {
                result.latency_ms = elapsed_ms(started);
                self.record_request(
                    &input.context,
                    &result.provider,
                    &result.model,
                    &result.usage,
                    result.latency_ms,
                    "SUCCEEDED",
                    None,
                    input.metadata,
                )
                .await?;
                self.meter_tokens(&input.context, &result.usage).await?;
                Ok(result)
            }
            Err(error) => {
                self.record_request(
                    &input.context,
                    &provider_name,
                    &model,
                    &AiUsage::default(),
                    elapsed_ms(started),
                    "FAILED",
                    Some(error.message.clone()),
                    input.metadata,
                )
                .await?;
                Err(error)
            }
        }
    }

    pub async fn transcribe(&self, input: TranscribeInput) -> AppResult<TranscribeResult> {
        let started = Instant::now();
        let provider_name = self.state.config.ai_provider.clone();
        let model = input
            .model
            .clone()
            .unwrap_or_else(|| match provider_name.as_str() {
                "openai" => self.state.config.openai_transcription_model.clone(),
                _ => "mock-transcription".to_string(),
            });

        match providers::transcribe(&self.state, input.clone(), &model).await {
            Ok(mut result) => {
                result.latency_ms = elapsed_ms(started);
                self.record_request(
                    &input.context,
                    &result.provider,
                    &result.model,
                    &result.usage,
                    result.latency_ms,
                    "SUCCEEDED",
                    None,
                    input.metadata,
                )
                .await?;
                Ok(result)
            }
            Err(error) => {
                self.record_request(
                    &input.context,
                    &provider_name,
                    &model,
                    &AiUsage::default(),
                    elapsed_ms(started),
                    "FAILED",
                    Some(error.message.clone()),
                    input.metadata,
                )
                .await?;
                Err(error)
            }
        }
    }

    async fn record_request(
        &self,
        context: &AiContext,
        provider: &str,
        model: &str,
        usage: &AiUsage,
        latency_ms: i32,
        status: &str,
        error: Option<String>,
        metadata: Option<Value>,
    ) -> AppResult<()> {
        sqlx::query(
            r#"
            INSERT INTO ai_requests
              (organization_id, user_id, provider, model, input_tokens, output_tokens, cost_usd, latency_ms, status, error, metadata)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            "#,
        )
        .bind(context.organization_id)
        .bind(context.user_id)
        .bind(provider)
        .bind(model)
        .bind(usage.input_tokens)
        .bind(usage.output_tokens)
        .bind(usage.cost_usd)
        .bind(latency_ms)
        .bind(status)
        .bind(error)
        .bind(metadata)
        .execute(&self.state.db)
        .await?;

        Ok(())
    }

    async fn meter_tokens(&self, context: &AiContext, usage: &AiUsage) -> AppResult<()> {
        if usage.total_tokens <= 0 {
            return Ok(());
        }

        crate::usage::record(
            &self.state,
            context.organization_id,
            context.user_id,
            "ai_tokens",
            usage.total_tokens,
            None,
        )
        .await?;

        Ok(())
    }
}

fn elapsed_ms(started: Instant) -> i32 {
    started.elapsed().as_millis().min(i32::MAX as u128) as i32
}
