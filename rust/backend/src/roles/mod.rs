use crate::{common::errors::AppResult, state::AppState};
use axum::{extract::State, routing::get, Json, Router};
use serde::Serialize;
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Serialize)]
struct RoleView {
    id: Uuid,
    name: String,
    description: Option<String>,
    permissions: Vec<String>,
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/", get(list))
}

async fn list(State(state): State<AppState>) -> AppResult<Json<Vec<RoleView>>> {
    let role_rows = sqlx::query("SELECT id, name, description FROM roles ORDER BY name")
        .fetch_all(&state.db)
        .await?;
    let mut roles = Vec::new();

    for row in role_rows {
        let role_id: Uuid = row.try_get("id")?;
        let permission_rows = sqlx::query(
            r#"
            SELECT p.key
            FROM permissions p
            JOIN role_permissions rp ON rp.permission_id = p.id
            WHERE rp.role_id = $1
            ORDER BY p.key
            "#,
        )
        .bind(role_id)
        .fetch_all(&state.db)
        .await?;

        roles.push(RoleView {
            id: role_id,
            name: row.try_get("name")?,
            description: row.try_get("description")?,
            permissions: permission_rows
                .iter()
                .map(|permission| permission.try_get("key"))
                .collect::<Result<Vec<String>, _>>()?,
        });
    }

    Ok(Json(roles))
}
