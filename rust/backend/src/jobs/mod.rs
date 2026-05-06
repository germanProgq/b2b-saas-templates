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
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Serialize)]
struct JobView {
    id: Uuid,
    organization_id: Uuid,
    created_by_id: Option<Uuid>,
    r#type: String,
    status: String,
    payload: Value,
    result: Option<Value>,
    attempts: i32,
    max_attempts: i32,
    error: Option<String>,
    run_at: chrono::DateTime<chrono::Utc>,
    started_at: Option<chrono::DateTime<chrono::Utc>>,
    finished_at: Option<chrono::DateTime<chrono::Utc>>,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Deserialize)]
struct CreateJobRequest {
    r#type: String,
    payload: Value,
    run_at: Option<chrono::DateTime<chrono::Utc>>,
    max_attempts: Option<i32>,
}

impl Validate for CreateJobRequest {
    fn validate(&self) -> AppResult<()> {
        if self.r#type.trim().is_empty() {
            return Err(validation_error("type", "is required"));
        }
        if self.max_attempts.unwrap_or(3) <= 0 {
            return Err(validation_error("max_attempts", "must be positive"));
        }
        Ok(())
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{job_id}", get(get_one))
        .route("/{job_id}/retry", post(retry))
        .route_layer(middleware::from_fn(|req, next| {
            require_permission("jobs:read", req, next)
        }))
}

async fn list(
    State(state): State<AppState>,
    tenant: TenantContext,
    Query(pagination): Query<Pagination>,
) -> AppResult<Json<Page<JobView>>> {
    let rows = sqlx::query(
        r#"
        SELECT id, organization_id, created_by_id, type, status, payload, result, attempts, max_attempts,
               error, run_at, started_at, finished_at, created_at, updated_at
        FROM jobs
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
        .map(job_from_row)
        .collect::<AppResult<Vec<_>>>()?;
    Ok(Json(Page::new(data, &pagination)))
}

async fn get_one(
    State(state): State<AppState>,
    tenant: TenantContext,
    Path(job_id): Path<Uuid>,
) -> AppResult<Json<JobView>> {
    let row = sqlx::query(
        r#"
        SELECT id, organization_id, created_by_id, type, status, payload, result, attempts, max_attempts,
               error, run_at, started_at, finished_at, created_at, updated_at
        FROM jobs
        WHERE id = $1 AND organization_id = $2
        "#,
    )
    .bind(job_id)
    .bind(tenant.organization_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::not_found("job_not_found", "Job not found"))?;

    Ok(Json(job_from_row(&row)?))
}

async fn create(
    State(state): State<AppState>,
    tenant: TenantContext,
    auth_user: AuthUser,
    ValidatedJson(input): ValidatedJson<CreateJobRequest>,
) -> AppResult<Json<JobView>> {
    if !tenant.permissions.contains("jobs:write") {
        return Err(AppError::forbidden(
            "permission_denied",
            "Missing permission jobs:write",
        ));
    }

    let row = sqlx::query(
        r#"
        INSERT INTO jobs (organization_id, created_by_id, type, payload, run_at, max_attempts)
        VALUES ($1, $2, $3, $4, COALESCE($5, now()), COALESCE($6, 3))
        RETURNING id, organization_id, created_by_id, type, status, payload, result, attempts, max_attempts,
                  error, run_at, started_at, finished_at, created_at, updated_at
        "#,
    )
    .bind(tenant.organization_id)
    .bind(auth_user.id)
    .bind(&input.r#type)
    .bind(input.payload)
    .bind(input.run_at)
    .bind(input.max_attempts)
    .fetch_one(&state.db)
    .await?;

    let job = job_from_row(&row)?;
    crate::audit_logs::record(
        &state,
        &tenant,
        Some(&auth_user),
        "job.create",
        "job",
        Some(job.id),
        None,
    )
    .await?;

    Ok(Json(job))
}

async fn retry(
    State(state): State<AppState>,
    tenant: TenantContext,
    auth_user: AuthUser,
    Path(job_id): Path<Uuid>,
) -> AppResult<Json<JobView>> {
    if !tenant.permissions.contains("jobs:write") {
        return Err(AppError::forbidden(
            "permission_denied",
            "Missing permission jobs:write",
        ));
    }

    let row = sqlx::query(
        r#"
        UPDATE jobs
        SET status = 'QUEUED', error = NULL, run_at = now()
        WHERE id = $1 AND organization_id = $2
        RETURNING id, organization_id, created_by_id, type, status, payload, result, attempts, max_attempts,
                  error, run_at, started_at, finished_at, created_at, updated_at
        "#,
    )
    .bind(job_id)
    .bind(tenant.organization_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::not_found("job_not_found", "Job not found"))?;

    crate::audit_logs::record(
        &state,
        &tenant,
        Some(&auth_user),
        "job.retry",
        "job",
        Some(job_id),
        None,
    )
    .await?;

    Ok(Json(job_from_row(&row)?))
}

fn job_from_row(row: &sqlx::postgres::PgRow) -> AppResult<JobView> {
    Ok(JobView {
        id: row.try_get("id")?,
        organization_id: row.try_get("organization_id")?,
        created_by_id: row.try_get("created_by_id")?,
        r#type: row.try_get("type")?,
        status: row.try_get("status")?,
        payload: row.try_get("payload")?,
        result: row.try_get("result")?,
        attempts: row.try_get("attempts")?,
        max_attempts: row.try_get("max_attempts")?,
        error: row.try_get("error")?,
        run_at: row.try_get("run_at")?,
        started_at: row.try_get("started_at")?,
        finished_at: row.try_get("finished_at")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}
