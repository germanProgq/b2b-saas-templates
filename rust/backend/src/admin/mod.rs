use crate::{
    common::{errors::AppResult, middleware},
    state::AppState,
};
use axum::{extract::State, middleware as axum_middleware, routing::get, Json, Router};
use serde_json::{json, Value};
use sqlx::{Column, Row};

pub fn routes(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/users", get(users))
        .route("/organizations", get(organizations))
        .route("/usage", get(usage))
        .route("/failed-jobs", get(failed_jobs))
        .route("/ai-costs", get(ai_costs))
        .route_layer(axum_middleware::from_fn_with_state(
            state,
            middleware::require_admin,
        ))
}

async fn users(State(state): State<AppState>) -> AppResult<Json<Vec<Value>>> {
    let rows = sqlx::query(
        r#"
        SELECT id, email, name, status, last_login_at, created_at
        FROM users
        ORDER BY created_at DESC
        LIMIT 100
        "#,
    )
    .fetch_all(&state.db)
    .await?;

    Ok(Json(rows_to_values(rows)?))
}

async fn organizations(State(state): State<AppState>) -> AppResult<Json<Vec<Value>>> {
    let rows = sqlx::query(
        r#"
        SELECT id, name, slug, status, stripe_customer_id, created_at
        FROM organizations
        ORDER BY created_at DESC
        LIMIT 100
        "#,
    )
    .fetch_all(&state.db)
    .await?;

    Ok(Json(rows_to_values(rows)?))
}

async fn usage(State(state): State<AppState>) -> AppResult<Json<Vec<Value>>> {
    let rows = sqlx::query(
        r#"
        SELECT organization_id, event_type, COALESCE(SUM(quantity), 0)::bigint AS total
        FROM usage_events
        WHERE created_at >= now() - interval '30 days'
        GROUP BY organization_id, event_type
        ORDER BY total DESC
        LIMIT 100
        "#,
    )
    .fetch_all(&state.db)
    .await?;

    let values = rows
        .into_iter()
        .map(|row| {
            Ok(json!({
                "organization_id": row.try_get::<uuid::Uuid, _>("organization_id")?,
                "event_type": row.try_get::<String, _>("event_type")?,
                "total": row.try_get::<i64, _>("total")?,
            }))
        })
        .collect::<AppResult<Vec<_>>>()?;

    Ok(Json(values))
}

async fn failed_jobs(State(state): State<AppState>) -> AppResult<Json<Vec<Value>>> {
    let rows = sqlx::query(
        r#"
        SELECT id, organization_id, type, attempts, max_attempts, error, created_at
        FROM jobs
        WHERE status = 'FAILED'
        ORDER BY created_at DESC
        LIMIT 100
        "#,
    )
    .fetch_all(&state.db)
    .await?;

    Ok(Json(rows_to_values(rows)?))
}

async fn ai_costs(State(state): State<AppState>) -> AppResult<Json<Value>> {
    let row = sqlx::query(
        r#"
        SELECT COALESCE(SUM(cost_usd), 0)::text AS cost_usd,
               COALESCE(SUM(input_tokens + output_tokens), 0)::bigint AS total_tokens,
               COUNT(*)::bigint AS requests
        FROM ai_requests
        WHERE created_at >= now() - interval '30 days'
        "#,
    )
    .fetch_one(&state.db)
    .await?;

    Ok(Json(json!({
        "last_30_days": {
            "cost_usd": row.try_get::<String, _>("cost_usd")?,
            "total_tokens": row.try_get::<i64, _>("total_tokens")?,
            "requests": row.try_get::<i64, _>("requests")?
        }
    })))
}

fn rows_to_values(rows: Vec<sqlx::postgres::PgRow>) -> AppResult<Vec<Value>> {
    rows.into_iter()
        .map(|row| {
            let mut value = serde_json::Map::new();
            for column in row.columns() {
                let name = column.name();
                if let Ok(v) = row.try_get::<uuid::Uuid, _>(name) {
                    value.insert(name.to_string(), json!(v));
                } else if let Ok(v) = row.try_get::<Option<uuid::Uuid>, _>(name) {
                    value.insert(name.to_string(), json!(v));
                } else if let Ok(v) = row.try_get::<String, _>(name) {
                    value.insert(name.to_string(), json!(v));
                } else if let Ok(v) = row.try_get::<Option<String>, _>(name) {
                    value.insert(name.to_string(), json!(v));
                } else if let Ok(v) = row.try_get::<i32, _>(name) {
                    value.insert(name.to_string(), json!(v));
                } else if let Ok(v) = row.try_get::<Option<i32>, _>(name) {
                    value.insert(name.to_string(), json!(v));
                } else if let Ok(v) = row.try_get::<chrono::DateTime<chrono::Utc>, _>(name) {
                    value.insert(name.to_string(), json!(v));
                } else if let Ok(v) = row.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>(name)
                {
                    value.insert(name.to_string(), json!(v));
                }
            }
            Ok(Value::Object(value))
        })
        .collect()
}
