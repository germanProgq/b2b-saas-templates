use crate::{
    common::{
        errors::{validation_error, AppResult},
        middleware::{require_permission, AuthUser, TenantContext},
        pagination::{Page, Pagination},
        validation::{Validate, ValidatedJson},
    },
    state::AppState,
};
use axum::{
    extract::{Query, State},
    middleware,
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Serialize)]
pub struct UsageEvent {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub user_id: Option<Uuid>,
    pub event_type: String,
    pub quantity: i32,
    pub metadata: Option<Value>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Deserialize)]
struct RecordUsageRequest {
    event_type: String,
    quantity: i32,
    metadata: Option<Value>,
}

impl Validate for RecordUsageRequest {
    fn validate(&self) -> AppResult<()> {
        if self.event_type.trim().is_empty() {
            return Err(validation_error("event_type", "is required"));
        }
        if self.quantity <= 0 {
            return Err(validation_error("quantity", "must be positive"));
        }
        Ok(())
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(record_route))
        .route("/summary", get(summary))
        .route_layer(middleware::from_fn(|req, next| {
            require_permission("usage:read", req, next)
        }))
}

async fn list(
    State(state): State<AppState>,
    tenant: TenantContext,
    Query(pagination): Query<Pagination>,
) -> AppResult<Json<Page<UsageEvent>>> {
    let rows = sqlx::query(
        r#"
        SELECT id, organization_id, user_id, event_type, quantity, metadata, created_at
        FROM usage_events
        WHERE organization_id = $1
        ORDER BY created_at DESC
        LIMIT $2 OFFSET $3
        "#,
    )
    .bind(tenant.organization_id)
    .bind(pagination.limit())
    .bind(pagination.offset())
    .fetch_all(&state.db)
    .await?;

    let data = rows
        .iter()
        .map(usage_event_from_row)
        .collect::<AppResult<Vec<_>>>()?;
    Ok(Json(Page::new(data, &pagination)))
}

async fn summary(State(state): State<AppState>, tenant: TenantContext) -> AppResult<Json<Value>> {
    let rows = sqlx::query(
        r#"
        SELECT event_type, COALESCE(SUM(quantity), 0)::bigint AS total
        FROM usage_events
        WHERE organization_id = $1
          AND created_at >= date_trunc('month', now())
        GROUP BY event_type
        ORDER BY event_type
        "#,
    )
    .bind(tenant.organization_id)
    .fetch_all(&state.db)
    .await?;

    let mut totals = serde_json::Map::new();
    for row in rows {
        let event_type: String = row.try_get("event_type")?;
        let total: i64 = row.try_get("total")?;
        totals.insert(event_type, json!(total));
    }

    Ok(Json(json!({ "month_to_date": totals })))
}

async fn record_route(
    State(state): State<AppState>,
    tenant: TenantContext,
    auth_user: AuthUser,
    ValidatedJson(input): ValidatedJson<RecordUsageRequest>,
) -> AppResult<Json<UsageEvent>> {
    if !tenant.permissions.contains("usage:write") {
        return Err(crate::common::errors::AppError::forbidden(
            "permission_denied",
            "Missing permission usage:write",
        ));
    }

    let event = record(
        &state,
        tenant.organization_id,
        Some(auth_user.id),
        &input.event_type,
        input.quantity,
        input.metadata,
    )
    .await?;

    Ok(Json(event))
}

pub async fn record(
    state: &AppState,
    organization_id: Uuid,
    user_id: Option<Uuid>,
    event_type: &str,
    quantity: i32,
    metadata: Option<Value>,
) -> AppResult<UsageEvent> {
    let row = sqlx::query(
        r#"
        INSERT INTO usage_events (organization_id, user_id, event_type, quantity, metadata)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id, organization_id, user_id, event_type, quantity, metadata, created_at
        "#,
    )
    .bind(organization_id)
    .bind(user_id)
    .bind(event_type)
    .bind(quantity)
    .bind(metadata)
    .fetch_one(&state.db)
    .await?;

    usage_event_from_row(&row)
}

fn usage_event_from_row(row: &sqlx::postgres::PgRow) -> AppResult<UsageEvent> {
    Ok(UsageEvent {
        id: row.try_get("id")?,
        organization_id: row.try_get("organization_id")?,
        user_id: row.try_get("user_id")?,
        event_type: row.try_get("event_type")?,
        quantity: row.try_get("quantity")?,
        metadata: row.try_get("metadata")?,
        created_at: row.try_get("created_at")?,
    })
}
