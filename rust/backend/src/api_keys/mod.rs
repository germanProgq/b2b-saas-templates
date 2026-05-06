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
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Serialize)]
struct ApiKeyView {
    id: Uuid,
    name: String,
    key_prefix: String,
    scopes: Vec<String>,
    last_used_at: Option<chrono::DateTime<chrono::Utc>>,
    expires_at: Option<chrono::DateTime<chrono::Utc>>,
    revoked_at: Option<chrono::DateTime<chrono::Utc>>,
    created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize)]
struct CreateApiKeyResponse {
    key: ApiKeyView,
    secret: String,
}

#[derive(Debug, Deserialize)]
struct CreateApiKeyRequest {
    name: String,
    scopes: Vec<String>,
    expires_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl Validate for CreateApiKeyRequest {
    fn validate(&self) -> AppResult<()> {
        if self.name.trim().is_empty() {
            return Err(validation_error("name", "is required"));
        }
        if self.scopes.is_empty() {
            return Err(validation_error("scopes", "at least one scope is required"));
        }
        Ok(())
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{api_key_id}/revoke", post(revoke))
        .route_layer(middleware::from_fn(|req, next| {
            require_permission("api_keys:read", req, next)
        }))
}

async fn list(
    State(state): State<AppState>,
    tenant: TenantContext,
) -> AppResult<Json<Vec<ApiKeyView>>> {
    let rows = sqlx::query(
        r#"
        SELECT id, name, key_prefix, scopes, last_used_at, expires_at, revoked_at, created_at
        FROM api_keys
        WHERE organization_id = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(tenant.organization_id)
    .fetch_all(&state.db)
    .await?;

    rows.iter()
        .map(api_key_from_row)
        .collect::<AppResult<Vec<_>>>()
        .map(Json)
}

async fn create(
    State(state): State<AppState>,
    tenant: TenantContext,
    auth_user: AuthUser,
    ValidatedJson(input): ValidatedJson<CreateApiKeyRequest>,
) -> AppResult<Json<CreateApiKeyResponse>> {
    if !tenant.permissions.contains("api_keys:write") {
        return Err(AppError::forbidden(
            "permission_denied",
            "Missing permission api_keys:write",
        ));
    }

    let (secret, prefix, hash) = utils::generate_api_key();
    let row = sqlx::query(
        r#"
        INSERT INTO api_keys (organization_id, name, key_prefix, key_hash, scopes, expires_at)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id, name, key_prefix, scopes, last_used_at, expires_at, revoked_at, created_at
        "#,
    )
    .bind(tenant.organization_id)
    .bind(&input.name)
    .bind(prefix)
    .bind(hash)
    .bind(&input.scopes)
    .bind(input.expires_at)
    .fetch_one(&state.db)
    .await?;

    let key = api_key_from_row(&row)?;
    crate::audit_logs::record(
        &state,
        &tenant,
        Some(&auth_user),
        "api_key.create",
        "api_key",
        Some(key.id),
        None,
    )
    .await?;

    Ok(Json(CreateApiKeyResponse { key, secret }))
}

async fn revoke(
    State(state): State<AppState>,
    tenant: TenantContext,
    auth_user: AuthUser,
    Path(api_key_id): Path<Uuid>,
) -> AppResult<Json<ApiKeyView>> {
    if !tenant.permissions.contains("api_keys:write") {
        return Err(AppError::forbidden(
            "permission_denied",
            "Missing permission api_keys:write",
        ));
    }

    let row = sqlx::query(
        r#"
        UPDATE api_keys
        SET revoked_at = now()
        WHERE id = $1 AND organization_id = $2
        RETURNING id, name, key_prefix, scopes, last_used_at, expires_at, revoked_at, created_at
        "#,
    )
    .bind(api_key_id)
    .bind(tenant.organization_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::not_found("api_key_not_found", "API key not found"))?;

    crate::audit_logs::record(
        &state,
        &tenant,
        Some(&auth_user),
        "api_key.revoke",
        "api_key",
        Some(api_key_id),
        None,
    )
    .await?;

    Ok(Json(api_key_from_row(&row)?))
}

fn api_key_from_row(row: &sqlx::postgres::PgRow) -> AppResult<ApiKeyView> {
    Ok(ApiKeyView {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        key_prefix: row.try_get("key_prefix")?,
        scopes: row.try_get("scopes")?,
        last_used_at: row.try_get("last_used_at")?,
        expires_at: row.try_get("expires_at")?,
        revoked_at: row.try_get("revoked_at")?,
        created_at: row.try_get("created_at")?,
    })
}
