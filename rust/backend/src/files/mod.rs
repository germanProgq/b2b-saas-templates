mod storage;

use crate::{
    common::{
        errors::{validation_error, AppError, AppResult},
        middleware::{require_permission, AuthUser, TenantContext},
        pagination::{Page, Pagination},
        validation::{Validate, ValidatedJson},
    },
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    middleware,
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Serialize)]
struct FileView {
    id: Uuid,
    organization_id: Uuid,
    uploaded_by_id: Option<Uuid>,
    filename: String,
    mime_type: String,
    size_bytes: i32,
    storage_driver: String,
    storage_key: String,
    metadata: Option<Value>,
    created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Deserialize)]
struct CreateFileRequest {
    filename: String,
    mime_type: String,
    size_bytes: i32,
    metadata: Option<Value>,
}

impl Validate for CreateFileRequest {
    fn validate(&self) -> AppResult<()> {
        if self.filename.trim().is_empty() {
            return Err(validation_error("filename", "is required"));
        }
        if self.mime_type.trim().is_empty() {
            return Err(validation_error("mime_type", "is required"));
        }
        if self.size_bytes < 0 {
            return Err(validation_error("size_bytes", "must not be negative"));
        }
        Ok(())
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{file_id}", get(get_one))
        .route("/{file_id}/signed-url", get(signed_url))
        .route_layer(middleware::from_fn(|req, next| {
            require_permission("files:read", req, next)
        }))
}

async fn list(
    State(state): State<AppState>,
    tenant: TenantContext,
    Query(pagination): Query<Pagination>,
) -> AppResult<Json<Page<FileView>>> {
    let rows = sqlx::query(
        r#"
        SELECT id, organization_id, uploaded_by_id, filename, mime_type, size_bytes, storage_driver,
               storage_key, metadata, created_at
        FROM files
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
        .map(file_from_row)
        .collect::<AppResult<Vec<_>>>()?;
    Ok(Json(Page::new(data, &pagination)))
}

async fn get_one(
    State(state): State<AppState>,
    tenant: TenantContext,
    Path(file_id): Path<Uuid>,
) -> AppResult<Json<FileView>> {
    let row = sqlx::query(
        r#"
        SELECT id, organization_id, uploaded_by_id, filename, mime_type, size_bytes, storage_driver,
               storage_key, metadata, created_at
        FROM files
        WHERE id = $1 AND organization_id = $2
        "#,
    )
    .bind(file_id)
    .bind(tenant.organization_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::not_found("file_not_found", "File not found"))?;

    Ok(Json(file_from_row(&row)?))
}

async fn create(
    State(state): State<AppState>,
    tenant: TenantContext,
    auth_user: AuthUser,
    ValidatedJson(input): ValidatedJson<CreateFileRequest>,
) -> AppResult<Json<FileView>> {
    if !tenant.permissions.contains("files:write") {
        return Err(AppError::forbidden(
            "permission_denied",
            "Missing permission files:write",
        ));
    }

    let storage_key = storage::storage_key(tenant.organization_id, &input.filename);
    let row = sqlx::query(
        r#"
        INSERT INTO files (organization_id, uploaded_by_id, filename, mime_type, size_bytes, storage_driver, storage_key, metadata)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING id, organization_id, uploaded_by_id, filename, mime_type, size_bytes, storage_driver,
                  storage_key, metadata, created_at
        "#,
    )
    .bind(tenant.organization_id)
    .bind(auth_user.id)
    .bind(&input.filename)
    .bind(&input.mime_type)
    .bind(input.size_bytes)
    .bind(&state.config.file_storage_driver)
    .bind(storage_key)
    .bind(input.metadata)
    .fetch_one(&state.db)
    .await?;

    let file = file_from_row(&row)?;
    crate::usage::record(
        &state,
        tenant.organization_id,
        Some(auth_user.id),
        "files_processed",
        1,
        None,
    )
    .await?;

    Ok(Json(file))
}

async fn signed_url(
    State(state): State<AppState>,
    tenant: TenantContext,
    Path(file_id): Path<Uuid>,
) -> AppResult<Json<serde_json::Value>> {
    let row = sqlx::query("SELECT storage_key FROM files WHERE id = $1 AND organization_id = $2")
        .bind(file_id)
        .bind(tenant.organization_id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::not_found("file_not_found", "File not found"))?;
    let storage_key: String = row.try_get("storage_key")?;

    Ok(Json(storage::signed_url(&state, &storage_key)))
}

fn file_from_row(row: &sqlx::postgres::PgRow) -> AppResult<FileView> {
    Ok(FileView {
        id: row.try_get("id")?,
        organization_id: row.try_get("organization_id")?,
        uploaded_by_id: row.try_get("uploaded_by_id")?,
        filename: row.try_get("filename")?,
        mime_type: row.try_get("mime_type")?,
        size_bytes: row.try_get("size_bytes")?,
        storage_driver: row.try_get("storage_driver")?,
        storage_key: row.try_get("storage_key")?,
        metadata: row.try_get("metadata")?,
        created_at: row.try_get("created_at")?,
    })
}
