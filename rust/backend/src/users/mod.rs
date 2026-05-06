use crate::{
    auth::public_user_from_row,
    common::{
        errors::{validation_error, AppResult},
        middleware::AuthUser,
        validation::{Validate, ValidatedJson},
    },
    state::AppState,
};
use axum::{extract::State, routing::get, routing::patch, Json, Router};
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Deserialize)]
struct UpdateProfileRequest {
    name: Option<String>,
    preferences: Option<Value>,
}

impl Validate for UpdateProfileRequest {
    fn validate(&self) -> AppResult<()> {
        if self
            .name
            .as_ref()
            .is_some_and(|name| name.trim().is_empty())
        {
            return Err(validation_error("name", "cannot be empty"));
        }
        Ok(())
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/me", get(me).patch(update_me))
        .route("/me/status", patch(update_status))
}

async fn me(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<crate::auth::PublicUser>> {
    let row = sqlx::query(
        r#"
        SELECT id, email, name, status, preferences, last_login_at, email_verified_at, created_at, updated_at
        FROM users
        WHERE id = $1
        "#,
    )
    .bind(auth_user.id)
    .fetch_one(&state.db)
    .await?;

    Ok(Json(public_user_from_row(&row)?))
}

async fn update_me(
    State(state): State<AppState>,
    auth_user: AuthUser,
    ValidatedJson(input): ValidatedJson<UpdateProfileRequest>,
) -> AppResult<Json<crate::auth::PublicUser>> {
    let row = sqlx::query(
        r#"
        UPDATE users
        SET name = COALESCE($2, name),
            preferences = COALESCE($3, preferences)
        WHERE id = $1
        RETURNING id, email, name, status, preferences, last_login_at, email_verified_at, created_at, updated_at
        "#,
    )
    .bind(auth_user.id)
    .bind(input.name.as_deref())
    .bind(input.preferences)
    .fetch_one(&state.db)
    .await?;

    Ok(Json(public_user_from_row(&row)?))
}

async fn update_status(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<Value>> {
    let status: String = sqlx::query_scalar("SELECT status FROM users WHERE id = $1")
        .bind(auth_user.id)
        .fetch_one(&state.db)
        .await?;

    Ok(Json(serde_json::json!({ "status": status })))
}
