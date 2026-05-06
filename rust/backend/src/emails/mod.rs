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
    extract::{Query, State},
    middleware,
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Serialize)]
struct EmailView {
    id: Uuid,
    to: String,
    subject: String,
    template: String,
    payload: Option<Value>,
    status: String,
    error: Option<String>,
    sent_at: Option<chrono::DateTime<chrono::Utc>>,
    created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Deserialize)]
struct CreateEmailRequest {
    to: String,
    subject: String,
    template: String,
    payload: Option<Value>,
}

impl Validate for CreateEmailRequest {
    fn validate(&self) -> AppResult<()> {
        if !self.to.contains('@') {
            return Err(validation_error("to", "must be a valid email"));
        }
        if self.subject.trim().is_empty() {
            return Err(validation_error("subject", "is required"));
        }
        if self.template.trim().is_empty() {
            return Err(validation_error("template", "is required"));
        }
        Ok(())
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route_layer(middleware::from_fn(|req, next| {
            require_permission("emails:read", req, next)
        }))
}

async fn list(
    State(state): State<AppState>,
    tenant: TenantContext,
    Query(pagination): Query<Pagination>,
) -> AppResult<Json<Page<EmailView>>> {
    let rows = sqlx::query(
        r#"
        SELECT id, "to", subject, template, payload, status, error, sent_at, created_at
        FROM emails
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
        .map(email_from_row)
        .collect::<AppResult<Vec<_>>>()?;
    Ok(Json(Page::new(data, &pagination)))
}

async fn create(
    State(state): State<AppState>,
    tenant: TenantContext,
    auth_user: AuthUser,
    ValidatedJson(input): ValidatedJson<CreateEmailRequest>,
) -> AppResult<Json<EmailView>> {
    if !tenant.permissions.contains("emails:write") {
        return Err(AppError::forbidden(
            "permission_denied",
            "Missing permission emails:write",
        ));
    }

    let row = sqlx::query(
        r#"
        INSERT INTO emails (organization_id, user_id, "to", subject, template, payload)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id, "to", subject, template, payload, status, error, sent_at, created_at
        "#,
    )
    .bind(tenant.organization_id)
    .bind(auth_user.id)
    .bind(&input.to)
    .bind(&input.subject)
    .bind(&input.template)
    .bind(input.payload)
    .fetch_one(&state.db)
    .await?;

    Ok(Json(email_from_row(&row)?))
}

fn email_from_row(row: &sqlx::postgres::PgRow) -> AppResult<EmailView> {
    Ok(EmailView {
        id: row.try_get("id")?,
        to: row.try_get("to")?,
        subject: row.try_get("subject")?,
        template: row.try_get("template")?,
        payload: row.try_get("payload")?,
        status: row.try_get("status")?,
        error: row.try_get("error")?,
        sent_at: row.try_get("sent_at")?,
        created_at: row.try_get("created_at")?,
    })
}
