use crate::{
    common::{
        errors::{validation_error, AppError, AppResult},
        middleware::{require_permission, AuthUser, TenantContext},
        utils,
        validation::{Validate, ValidatedJson},
    },
    state::AppState,
};
use axum::{
    extract::{Path, State},
    middleware,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Serialize)]
struct WebhookView {
    id: Uuid,
    url: String,
    events: Vec<String>,
    is_active: bool,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Deserialize)]
struct CreateWebhookRequest {
    url: String,
    events: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct InboundWebhookPayload {
    event_type: String,
    payload: Value,
}

impl Validate for CreateWebhookRequest {
    fn validate(&self) -> AppResult<()> {
        if !(self.url.starts_with("https://") || self.url.starts_with("http://localhost")) {
            return Err(validation_error("url", "must be https or localhost"));
        }
        if self.events.is_empty() {
            return Err(validation_error("events", "at least one event is required"));
        }
        Ok(())
    }
}

impl Validate for InboundWebhookPayload {
    fn validate(&self) -> AppResult<()> {
        if self.event_type.trim().is_empty() {
            return Err(validation_error("event_type", "is required"));
        }
        Ok(())
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/deliveries", get(deliveries))
        .route_layer(middleware::from_fn(|req, next| {
            require_permission("webhooks:read", req, next)
        }))
}

pub fn inbound_routes() -> Router<AppState> {
    Router::new().route("/{organization_id}", post(inbound))
}

async fn list(
    State(state): State<AppState>,
    tenant: TenantContext,
) -> AppResult<Json<Vec<WebhookView>>> {
    let rows = sqlx::query(
        r#"
        SELECT id, url, events, is_active, created_at, updated_at
        FROM webhooks
        WHERE organization_id = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(tenant.organization_id)
    .fetch_all(&state.db)
    .await?;

    rows.iter()
        .map(webhook_from_row)
        .collect::<AppResult<Vec<_>>>()
        .map(Json)
}

async fn create(
    State(state): State<AppState>,
    tenant: TenantContext,
    auth_user: AuthUser,
    ValidatedJson(input): ValidatedJson<CreateWebhookRequest>,
) -> AppResult<Json<Value>> {
    if !tenant.permissions.contains("webhooks:write") {
        return Err(AppError::forbidden(
            "permission_denied",
            "Missing permission webhooks:write",
        ));
    }

    let secret = utils::generate_token("whsec");
    let secret_hash = utils::sha256_hex(&secret);
    let row = sqlx::query(
        r#"
        INSERT INTO webhooks (organization_id, url, secret_hash, events)
        VALUES ($1, $2, $3, $4)
        RETURNING id, url, events, is_active, created_at, updated_at
        "#,
    )
    .bind(tenant.organization_id)
    .bind(&input.url)
    .bind(secret_hash)
    .bind(&input.events)
    .fetch_one(&state.db)
    .await?;

    let webhook = webhook_from_row(&row)?;
    crate::audit_logs::record(
        &state,
        &tenant,
        Some(&auth_user),
        "webhook.create",
        "webhook",
        Some(webhook.id),
        None,
    )
    .await?;

    Ok(Json(json!({ "webhook": webhook, "secret": secret })))
}

async fn deliveries(
    State(state): State<AppState>,
    tenant: TenantContext,
) -> AppResult<Json<Vec<Value>>> {
    let rows = sqlx::query(
        r#"
        SELECT id, webhook_id, event_type, payload, status, response_status, response_body,
               attempts, next_attempt_at, created_at
        FROM webhook_deliveries
        WHERE organization_id = $1
        ORDER BY created_at DESC
        LIMIT 100
        "#,
    )
    .bind(tenant.organization_id)
    .fetch_all(&state.db)
    .await?;

    let deliveries = rows
        .into_iter()
        .map(|row| {
            Ok(json!({
                "id": row.try_get::<Uuid, _>("id")?,
                "webhook_id": row.try_get::<Option<Uuid>, _>("webhook_id")?,
                "event_type": row.try_get::<String, _>("event_type")?,
                "payload": row.try_get::<Value, _>("payload")?,
                "status": row.try_get::<String, _>("status")?,
                "response_status": row.try_get::<Option<i32>, _>("response_status")?,
                "response_body": row.try_get::<Option<String>, _>("response_body")?,
                "attempts": row.try_get::<i32, _>("attempts")?,
                "next_attempt_at": row.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("next_attempt_at")?,
                "created_at": row.try_get::<chrono::DateTime<chrono::Utc>, _>("created_at")?,
            }))
        })
        .collect::<AppResult<Vec<_>>>()?;

    Ok(Json(deliveries))
}

async fn inbound(
    State(state): State<AppState>,
    Path(organization_id): Path<Uuid>,
    ValidatedJson(input): ValidatedJson<InboundWebhookPayload>,
) -> AppResult<Json<Value>> {
    sqlx::query(
        r#"
        INSERT INTO webhook_deliveries (organization_id, event_type, payload, status)
        VALUES ($1, $2, $3, 'PENDING')
        "#,
    )
    .bind(organization_id)
    .bind(&input.event_type)
    .bind(input.payload)
    .execute(&state.db)
    .await?;

    Ok(Json(json!({ "received": true })))
}

fn webhook_from_row(row: &sqlx::postgres::PgRow) -> AppResult<WebhookView> {
    Ok(WebhookView {
        id: row.try_get("id")?,
        url: row.try_get("url")?,
        events: row.try_get("events")?,
        is_active: row.try_get("is_active")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}
