use crate::{
    common::{
        errors::AppResult,
        middleware::{require_permission, AuthUser, TenantContext},
        pagination::{Page, Pagination},
    },
    state::AppState,
};
use axum::{
    extract::{Query, State},
    middleware,
    routing::get,
    Json, Router,
};
use serde::Serialize;
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Serialize)]
pub struct AuditLog {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub user_id: Option<Uuid>,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<Uuid>,
    pub metadata: Option<Value>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list))
        .route_layer(middleware::from_fn(|req, next| {
            require_permission("audit_logs:read", req, next)
        }))
}

async fn list(
    State(state): State<AppState>,
    tenant: TenantContext,
    Query(pagination): Query<Pagination>,
) -> AppResult<Json<Page<AuditLog>>> {
    let rows = sqlx::query(
        r#"
        SELECT id, organization_id, user_id, action, entity_type, entity_id, metadata, created_at
        FROM audit_logs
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
        .map(|row| {
            Ok(AuditLog {
                id: row.try_get("id")?,
                organization_id: row.try_get("organization_id")?,
                user_id: row.try_get("user_id")?,
                action: row.try_get("action")?,
                entity_type: row.try_get("entity_type")?,
                entity_id: row.try_get("entity_id")?,
                metadata: row.try_get("metadata")?,
                created_at: row.try_get("created_at")?,
            })
        })
        .collect::<AppResult<Vec<_>>>()?;

    Ok(Json(Page::new(data, &pagination)))
}

pub async fn record(
    state: &AppState,
    tenant: &TenantContext,
    user: Option<&AuthUser>,
    action: &str,
    entity_type: &str,
    entity_id: Option<Uuid>,
    metadata: Option<Value>,
) -> AppResult<()> {
    sqlx::query(
        r#"
        INSERT INTO audit_logs (organization_id, user_id, action, entity_type, entity_id, metadata)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(tenant.organization_id)
    .bind(user.map(|user| user.id))
    .bind(action)
    .bind(entity_type)
    .bind(entity_id)
    .bind(metadata)
    .execute(&state.db)
    .await?;

    Ok(())
}
