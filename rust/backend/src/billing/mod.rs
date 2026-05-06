use crate::{
    common::{
        errors::{AppError, AppResult},
        middleware::{require_permission, AuthUser, TenantContext},
        utils,
    },
    state::AppState,
};
use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    middleware,
    routing::{get, post},
    Json, Router,
};
use serde::Serialize;
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Serialize)]
struct PlanView {
    id: Uuid,
    name: String,
    stripe_price_id: Option<String>,
    monthly_price_usd: String,
    limits: Value,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(subscription))
        .route("/plans", get(plans))
        .route("/checkout", post(create_checkout))
        .route_layer(middleware::from_fn(|req, next| {
            require_permission("billing:read", req, next)
        }))
}

pub fn stripe_webhook_routes() -> Router<AppState> {
    Router::new().route("/", post(stripe_webhook))
}

async fn plans(State(state): State<AppState>) -> AppResult<Json<Vec<PlanView>>> {
    let rows = sqlx::query(
        "SELECT id, name, stripe_price_id, monthly_price_usd::text, limits FROM plans ORDER BY monthly_price_usd",
    )
    .fetch_all(&state.db)
    .await?;

    rows.iter()
        .map(|row| {
            Ok(PlanView {
                id: row.try_get("id")?,
                name: row.try_get("name")?,
                stripe_price_id: row.try_get("stripe_price_id")?,
                monthly_price_usd: row.try_get("monthly_price_usd")?,
                limits: row.try_get("limits")?,
            })
        })
        .collect::<AppResult<Vec<_>>>()
        .map(Json)
}

async fn subscription(
    State(state): State<AppState>,
    tenant: TenantContext,
) -> AppResult<Json<Value>> {
    let row = sqlx::query(
        r#"
        SELECT s.id, s.status, s.stripe_subscription_id, s.current_period_start, s.current_period_end,
               s.cancel_at_period_end, p.name AS plan_name, p.limits
        FROM subscriptions s
        LEFT JOIN plans p ON p.id = s.plan_id
        WHERE s.organization_id = $1
        ORDER BY s.created_at DESC
        LIMIT 1
        "#,
    )
    .bind(tenant.organization_id)
    .fetch_optional(&state.db)
    .await?;

    let body = if let Some(row) = row {
        json!({
            "id": row.try_get::<Uuid, _>("id")?,
            "status": row.try_get::<String, _>("status")?,
            "stripe_subscription_id": row.try_get::<Option<String>, _>("stripe_subscription_id")?,
            "current_period_start": row.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("current_period_start")?,
            "current_period_end": row.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("current_period_end")?,
            "cancel_at_period_end": row.try_get::<bool, _>("cancel_at_period_end")?,
            "plan_name": row.try_get::<Option<String>, _>("plan_name")?,
            "limits": row.try_get::<Option<Value>, _>("limits")?,
        })
    } else {
        json!({ "status": "none" })
    };

    Ok(Json(body))
}

async fn create_checkout(
    State(state): State<AppState>,
    tenant: TenantContext,
    auth_user: AuthUser,
) -> AppResult<Json<Value>> {
    if !tenant.permissions.contains("billing:write") {
        return Err(AppError::forbidden(
            "permission_denied",
            "Missing permission billing:write",
        ));
    }

    crate::audit_logs::record(
        &state,
        &tenant,
        Some(&auth_user),
        "billing.checkout.requested",
        "subscription",
        None,
        None,
    )
    .await?;

    Ok(Json(json!({
        "checkout_url": null,
        "stripe_configured": state.config.stripe_secret_key.is_some(),
        "message": "Wire Stripe Checkout here with STRIPE_SECRET_KEY and your price ids."
    })))
}

async fn stripe_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> AppResult<(StatusCode, Json<Value>)> {
    let signature = headers
        .get("stripe-signature")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let expected = utils::hmac_sha256_hex(&state.config.stripe_webhook_signing_secret, &body);

    if signature.is_empty() || expected.is_empty() {
        tracing::warn!("stripe webhook received without signature verification configured");
    }

    tracing::info!(
        signature_present = !signature.is_empty(),
        bytes = body.len(),
        "stripe webhook received"
    );

    Ok((StatusCode::OK, Json(json!({ "received": true }))))
}
