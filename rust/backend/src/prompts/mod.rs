use crate::{
    common::{
        errors::{validation_error, AppError, AppResult},
        middleware::{require_permission, AuthUser, TenantContext},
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
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Serialize)]
struct PromptView {
    id: Uuid,
    name: String,
    description: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize)]
struct PromptVersionView {
    id: Uuid,
    prompt_id: Uuid,
    name: String,
    version: i32,
    model: String,
    system_prompt: String,
    temperature: f64,
    output_schema: Option<Value>,
    is_active: bool,
    created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Deserialize)]
struct CreatePromptRequest {
    name: String,
    description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CreatePromptVersionRequest {
    name: String,
    model: String,
    system_prompt: String,
    temperature: Option<f64>,
    output_schema: Option<Value>,
    is_active: Option<bool>,
}

impl Validate for CreatePromptRequest {
    fn validate(&self) -> AppResult<()> {
        if self.name.trim().is_empty() {
            return Err(validation_error("name", "is required"));
        }
        Ok(())
    }
}

impl Validate for CreatePromptVersionRequest {
    fn validate(&self) -> AppResult<()> {
        if self.name.trim().is_empty() {
            return Err(validation_error("name", "is required"));
        }
        if self.model.trim().is_empty() {
            return Err(validation_error("model", "is required"));
        }
        if self.system_prompt.trim().is_empty() {
            return Err(validation_error("system_prompt", "is required"));
        }
        Ok(())
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route(
            "/{prompt_id}/versions",
            get(list_versions).post(create_version),
        )
        .route(
            "/{prompt_id}/versions/{version_id}/activate",
            post(activate_version),
        )
        .route_layer(middleware::from_fn(|req, next| {
            require_permission("prompts:read", req, next)
        }))
}

async fn list(
    State(state): State<AppState>,
    tenant: TenantContext,
) -> AppResult<Json<Vec<PromptView>>> {
    let rows = sqlx::query(
        r#"
        SELECT id, name, description, created_at, updated_at
        FROM prompts
        WHERE organization_id = $1
        ORDER BY name
        "#,
    )
    .bind(tenant.organization_id)
    .fetch_all(&state.db)
    .await?;

    rows.iter()
        .map(prompt_from_row)
        .collect::<AppResult<Vec<_>>>()
        .map(Json)
}

async fn create(
    State(state): State<AppState>,
    tenant: TenantContext,
    auth_user: AuthUser,
    ValidatedJson(input): ValidatedJson<CreatePromptRequest>,
) -> AppResult<Json<PromptView>> {
    ensure_prompt_write(&tenant)?;
    let row = sqlx::query(
        r#"
        INSERT INTO prompts (organization_id, name, description)
        VALUES ($1, $2, $3)
        RETURNING id, name, description, created_at, updated_at
        "#,
    )
    .bind(tenant.organization_id)
    .bind(&input.name)
    .bind(input.description)
    .fetch_one(&state.db)
    .await?;

    let prompt = prompt_from_row(&row)?;
    crate::audit_logs::record(
        &state,
        &tenant,
        Some(&auth_user),
        "prompt.create",
        "prompt",
        Some(prompt.id),
        None,
    )
    .await?;

    Ok(Json(prompt))
}

async fn list_versions(
    State(state): State<AppState>,
    tenant: TenantContext,
    Path(prompt_id): Path<Uuid>,
) -> AppResult<Json<Vec<PromptVersionView>>> {
    let rows = sqlx::query(
        r#"
        SELECT id, prompt_id, name, version, model, system_prompt, temperature, output_schema, is_active, created_at
        FROM prompt_versions
        WHERE organization_id = $1 AND prompt_id = $2
        ORDER BY version DESC
        "#,
    )
    .bind(tenant.organization_id)
    .bind(prompt_id)
    .fetch_all(&state.db)
    .await?;

    rows.iter()
        .map(prompt_version_from_row)
        .collect::<AppResult<Vec<_>>>()
        .map(Json)
}

async fn create_version(
    State(state): State<AppState>,
    tenant: TenantContext,
    auth_user: AuthUser,
    Path(prompt_id): Path<Uuid>,
    ValidatedJson(input): ValidatedJson<CreatePromptVersionRequest>,
) -> AppResult<Json<PromptVersionView>> {
    ensure_prompt_write(&tenant)?;
    let next_version: i32 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(version), 0) + 1 FROM prompt_versions WHERE prompt_id = $1",
    )
    .bind(prompt_id)
    .fetch_one(&state.db)
    .await?;

    let mut tx = state.db.begin().await?;
    if input.is_active.unwrap_or(false) {
        sqlx::query("UPDATE prompt_versions SET is_active = false WHERE prompt_id = $1")
            .bind(prompt_id)
            .execute(&mut *tx)
            .await?;
    }

    let row = sqlx::query(
        r#"
        INSERT INTO prompt_versions
          (organization_id, prompt_id, name, version, model, system_prompt, temperature, output_schema, is_active)
        VALUES ($1, $2, $3, $4, $5, $6, COALESCE($7, 0.2), $8, COALESCE($9, false))
        RETURNING id, prompt_id, name, version, model, system_prompt, temperature, output_schema, is_active, created_at
        "#,
    )
    .bind(tenant.organization_id)
    .bind(prompt_id)
    .bind(&input.name)
    .bind(next_version)
    .bind(&input.model)
    .bind(&input.system_prompt)
    .bind(input.temperature)
    .bind(input.output_schema)
    .bind(input.is_active)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    let version = prompt_version_from_row(&row)?;

    crate::audit_logs::record(
        &state,
        &tenant,
        Some(&auth_user),
        "prompt_version.create",
        "prompt_version",
        Some(version.id),
        None,
    )
    .await?;

    Ok(Json(version))
}

async fn activate_version(
    State(state): State<AppState>,
    tenant: TenantContext,
    auth_user: AuthUser,
    Path((prompt_id, version_id)): Path<(Uuid, Uuid)>,
) -> AppResult<Json<PromptVersionView>> {
    ensure_prompt_write(&tenant)?;
    let mut tx = state.db.begin().await?;

    sqlx::query("UPDATE prompt_versions SET is_active = false WHERE prompt_id = $1")
        .bind(prompt_id)
        .execute(&mut *tx)
        .await?;

    let row = sqlx::query(
        r#"
        UPDATE prompt_versions
        SET is_active = true
        WHERE id = $1 AND prompt_id = $2 AND organization_id = $3
        RETURNING id, prompt_id, name, version, model, system_prompt, temperature, output_schema, is_active, created_at
        "#,
    )
    .bind(version_id)
    .bind(prompt_id)
    .bind(tenant.organization_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("prompt_version_not_found", "Prompt version not found"))?;

    tx.commit().await?;
    let version = prompt_version_from_row(&row)?;

    crate::audit_logs::record(
        &state,
        &tenant,
        Some(&auth_user),
        "prompt_version.activate",
        "prompt_version",
        Some(version.id),
        None,
    )
    .await?;

    Ok(Json(version))
}

fn ensure_prompt_write(tenant: &TenantContext) -> AppResult<()> {
    if tenant.permissions.contains("prompts:write") {
        Ok(())
    } else {
        Err(AppError::forbidden(
            "permission_denied",
            "Missing permission prompts:write",
        ))
    }
}

fn prompt_from_row(row: &sqlx::postgres::PgRow) -> AppResult<PromptView> {
    Ok(PromptView {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        description: row.try_get("description")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

fn prompt_version_from_row(row: &sqlx::postgres::PgRow) -> AppResult<PromptVersionView> {
    Ok(PromptVersionView {
        id: row.try_get("id")?,
        prompt_id: row.try_get("prompt_id")?,
        name: row.try_get("name")?,
        version: row.try_get("version")?,
        model: row.try_get("model")?,
        system_prompt: row.try_get("system_prompt")?,
        temperature: row.try_get("temperature")?,
        output_schema: row.try_get("output_schema")?,
        is_active: row.try_get("is_active")?,
        created_at: row.try_get("created_at")?,
    })
}
