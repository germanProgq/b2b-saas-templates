use crate::common::{errors::not_found, middleware};
use crate::state::AppState;
use axum::{http::StatusCode, middleware as axum_middleware, routing::get, Json, Router};
use serde_json::json;
use std::time::Duration;
use tower_http::{
    cors::CorsLayer, limit::RequestBodyLimitLayer, timeout::TimeoutLayer, trace::TraceLayer,
};

pub fn router(state: AppState) -> Router {
    let auth_layer = axum_middleware::from_fn_with_state(state.clone(), middleware::require_auth);
    let organization_layer =
        axum_middleware::from_fn_with_state(state.clone(), middleware::resolve_organization);

    let tenant_routes = Router::new()
        .merge(crate::organizations::tenant_routes())
        .nest("/members", crate::members::routes())
        .nest("/billing", crate::billing::routes())
        .nest("/usage", crate::usage::routes())
        .nest("/ai", crate::ai::routes())
        .nest("/prompts", crate::prompts::routes())
        .nest("/files", crate::files::routes())
        .nest("/jobs", crate::jobs::routes())
        .nest("/api-keys", crate::api_keys::routes())
        .nest("/webhooks", crate::webhooks::routes())
        .nest("/audit-logs", crate::audit_logs::routes())
        .nest("/emails", crate::emails::routes())
        .route_layer(organization_layer)
        .route_layer(auth_layer.clone());

    let protected_routes = Router::new()
        .nest("/v1/users", crate::users::routes())
        .nest("/v1/roles", crate::roles::routes())
        .nest("/v1/admin", crate::admin::routes(state.clone()))
        .nest(
            "/v1/organizations",
            crate::organizations::collection_routes(),
        )
        .route_layer(auth_layer);

    Router::new()
        .route("/health", get(health))
        .nest("/v1/auth", crate::auth::routes(state.clone()))
        .nest(
            "/v1/billing/webhook",
            crate::billing::stripe_webhook_routes(),
        )
        .nest("/v1/webhooks/inbound", crate::webhooks::inbound_routes())
        .nest("/v1/organizations/{organization_id}", tenant_routes)
        .merge(protected_routes)
        .fallback(not_found)
        .layer(TraceLayer::new_for_http())
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(30),
        ))
        .layer(RequestBodyLimitLayer::new(10 * 1024 * 1024))
        .layer(CorsLayer::permissive())
        .layer(axum_middleware::from_fn_with_state(
            state.clone(),
            middleware::idempotency,
        ))
        .layer(axum_middleware::from_fn_with_state(
            state.clone(),
            middleware::rate_limit,
        ))
        .with_state(state)
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "ok": true }))
}
