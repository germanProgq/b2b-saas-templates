mod providers;
mod service;
mod types;

use crate::{
    common::{
        errors::{validation_error, AppResult},
        middleware::{require_permission, AuthUser, TenantContext},
        validation::{Validate, ValidatedJson},
    },
    state::AppState,
};
use axum::{extract::State, middleware, routing::post, Json, Router};
use serde::Deserialize;
use serde_json::Value;

pub use service::AiService;
pub use types::*;

#[derive(Debug, Deserialize)]
struct GenerateTextRequest {
    prompt: String,
    system_prompt: Option<String>,
    model: Option<String>,
    temperature: Option<f64>,
    metadata: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct GenerateJsonRequest {
    prompt: String,
    system_prompt: Option<String>,
    model: Option<String>,
    temperature: Option<f64>,
    output_schema: Option<Value>,
    metadata: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct EmbedRequest {
    input: Vec<String>,
    model: Option<String>,
    metadata: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct TranscribeRequest {
    file_url: String,
    filename: Option<String>,
    mime_type: Option<String>,
    model: Option<String>,
    metadata: Option<Value>,
}

impl Validate for GenerateTextRequest {
    fn validate(&self) -> AppResult<()> {
        if self.prompt.trim().is_empty() {
            return Err(validation_error("prompt", "is required"));
        }
        Ok(())
    }
}

impl Validate for GenerateJsonRequest {
    fn validate(&self) -> AppResult<()> {
        if self.prompt.trim().is_empty() {
            return Err(validation_error("prompt", "is required"));
        }
        Ok(())
    }
}

impl Validate for EmbedRequest {
    fn validate(&self) -> AppResult<()> {
        if self.input.is_empty() || self.input.iter().any(|item| item.trim().is_empty()) {
            return Err(validation_error("input", "must contain non-empty strings"));
        }
        Ok(())
    }
}

impl Validate for TranscribeRequest {
    fn validate(&self) -> AppResult<()> {
        if !(self.file_url.starts_with("https://") || self.file_url.starts_with("http://localhost"))
        {
            return Err(validation_error("file_url", "must be https or localhost"));
        }
        Ok(())
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/generate-text", post(generate_text))
        .route("/generate-json", post(generate_json))
        .route("/embed", post(embed))
        .route("/transcribe", post(transcribe))
        .route_layer(middleware::from_fn(|req, next| {
            require_permission("ai:run", req, next)
        }))
}

async fn generate_text(
    State(state): State<AppState>,
    tenant: TenantContext,
    auth_user: AuthUser,
    ValidatedJson(input): ValidatedJson<GenerateTextRequest>,
) -> AppResult<Json<TextResult>> {
    let service = AiService::new(state);
    let result = service
        .generate_text(GenerateTextInput {
            context: AiContext::new(tenant.organization_id, Some(auth_user.id)),
            prompt: input.prompt,
            system_prompt: input.system_prompt,
            model: input.model,
            temperature: input.temperature,
            metadata: input.metadata,
        })
        .await?;

    Ok(Json(result))
}

async fn generate_json(
    State(state): State<AppState>,
    tenant: TenantContext,
    auth_user: AuthUser,
    ValidatedJson(input): ValidatedJson<GenerateJsonRequest>,
) -> AppResult<Json<JsonResult>> {
    let service = AiService::new(state);
    let result = service
        .generate_json(GenerateJsonInput {
            context: AiContext::new(tenant.organization_id, Some(auth_user.id)),
            prompt: input.prompt,
            system_prompt: input.system_prompt,
            model: input.model,
            temperature: input.temperature,
            output_schema: input.output_schema,
            metadata: input.metadata,
        })
        .await?;

    Ok(Json(result))
}

async fn embed(
    State(state): State<AppState>,
    tenant: TenantContext,
    auth_user: AuthUser,
    ValidatedJson(input): ValidatedJson<EmbedRequest>,
) -> AppResult<Json<EmbedResult>> {
    let service = AiService::new(state);
    let result = service
        .embed(EmbedInput {
            context: AiContext::new(tenant.organization_id, Some(auth_user.id)),
            input: input.input,
            model: input.model,
            metadata: input.metadata,
        })
        .await?;

    Ok(Json(result))
}

async fn transcribe(
    State(state): State<AppState>,
    tenant: TenantContext,
    auth_user: AuthUser,
    ValidatedJson(input): ValidatedJson<TranscribeRequest>,
) -> AppResult<Json<TranscribeResult>> {
    let bytes = state
        .http
        .get(&input.file_url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    let service = AiService::new(state);
    let result = service
        .transcribe(TranscribeInput {
            context: AiContext::new(tenant.organization_id, Some(auth_user.id)),
            bytes: bytes.to_vec(),
            filename: input.filename.unwrap_or_else(|| "audio.bin".to_string()),
            mime_type: input
                .mime_type
                .unwrap_or_else(|| "application/octet-stream".to_string()),
            model: input.model,
            metadata: input.metadata,
        })
        .await?;

    Ok(Json(result))
}
