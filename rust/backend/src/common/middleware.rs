use crate::{
    common::{
        errors::{AppError, AppResult},
        utils,
    },
    state::AppState,
};
use axum::{
    extract::{ConnectInfo, FromRequestParts, State},
    http::{header, request::Parts, Method, Request, StatusCode},
    middleware::Next,
    response::Response,
};
use chrono::{Duration as ChronoDuration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::{
    collections::{HashMap, HashSet},
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::Mutex;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: Uuid,
    pub email: String,
    pub exp: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct AuthUser {
    pub id: Uuid,
    pub email: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct TenantContext {
    pub organization_id: Uuid,
    pub role: String,
    pub permissions: HashSet<String>,
}

#[derive(Clone, Default)]
pub struct RateLimiter {
    buckets: Arc<Mutex<HashMap<String, RateBucket>>>,
}

#[derive(Clone)]
struct RateBucket {
    window_start: Instant,
    count: u32,
}

#[derive(Clone, Default)]
pub struct IdempotencyStore {
    keys: Arc<Mutex<HashMap<String, Instant>>>,
}

pub fn sign_jwt(user: &AuthUser, state: &AppState) -> AppResult<String> {
    let expires_at = Utc::now() + ChronoDuration::seconds(state.config.jwt_expires_in_seconds);
    let claims = Claims {
        sub: user.id,
        email: user.email.clone(),
        exp: expires_at.timestamp() as usize,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.config.jwt_secret.as_bytes()),
    )
    .map_err(AppError::from)
}

pub async fn require_auth(
    State(state): State<AppState>,
    mut req: Request<axum::body::Body>,
    next: Next,
) -> AppResult<Response> {
    let token = bearer_token(&req)?;
    let claims = decode::<Claims>(
        token,
        &DecodingKey::from_secret(state.config.jwt_secret.as_bytes()),
        &Validation::default(),
    )?
    .claims;

    let row = sqlx::query("SELECT id, email, status FROM users WHERE id = $1")
        .bind(claims.sub)
        .fetch_optional(&state.db)
        .await?;

    let Some(row) = row else {
        return Err(AppError::unauthorized(
            "invalid_token",
            "User no longer exists",
        ));
    };

    let status: String = row.try_get("status")?;
    if status != "ACTIVE" {
        return Err(AppError::unauthorized(
            "inactive_user",
            "User is not active",
        ));
    }

    req.extensions_mut().insert(AuthUser {
        id: row.try_get("id")?,
        email: row.try_get("email")?,
    });

    Ok(next.run(req).await)
}

pub async fn resolve_organization(
    State(state): State<AppState>,
    mut req: Request<axum::body::Body>,
    next: Next,
) -> AppResult<Response> {
    let auth_user = req
        .extensions()
        .get::<AuthUser>()
        .cloned()
        .ok_or_else(|| AppError::unauthorized("auth_required", "Authentication is required"))?;
    let organization_id = organization_id_from_path(req.uri().path())?;

    let rows = sqlx::query(
        r#"
        SELECT r.name AS role, p.key AS permission
        FROM organization_members om
        JOIN roles r ON r.id = om.role_id
        LEFT JOIN role_permissions rp ON rp.role_id = r.id
        LEFT JOIN permissions p ON p.id = rp.permission_id
        WHERE om.organization_id = $1
          AND om.user_id = $2
          AND om.status = 'active'
        "#,
    )
    .bind(organization_id)
    .bind(auth_user.id)
    .fetch_all(&state.db)
    .await?;

    if rows.is_empty() {
        return Err(AppError::forbidden(
            "organization_access_denied",
            "You are not a member of this organization",
        ));
    }

    let role: String = rows[0].try_get("role")?;
    let permissions = rows
        .into_iter()
        .filter_map(|row| {
            row.try_get::<Option<String>, _>("permission")
                .ok()
                .flatten()
        })
        .collect::<HashSet<_>>();

    req.extensions_mut().insert(TenantContext {
        organization_id,
        role,
        permissions,
    });

    Ok(next.run(req).await)
}

pub async fn require_permission(
    permission: &'static str,
    req: Request<axum::body::Body>,
    next: Next,
) -> AppResult<Response> {
    let tenant = req.extensions().get::<TenantContext>().ok_or_else(|| {
        AppError::forbidden("tenant_required", "Organization context is required")
    })?;

    if tenant.permissions.contains(permission) {
        Ok(next.run(req).await)
    } else {
        Err(AppError::forbidden(
            "permission_denied",
            format!("Missing permission {permission}"),
        ))
    }
}

pub async fn require_admin(
    State(state): State<AppState>,
    req: Request<axum::body::Body>,
    next: Next,
) -> AppResult<Response> {
    let user = req
        .extensions()
        .get::<AuthUser>()
        .ok_or_else(|| AppError::unauthorized("auth_required", "Authentication is required"))?;

    if state
        .config
        .admin_emails
        .contains(&user.email.to_lowercase())
    {
        return Ok(next.run(req).await);
    }

    Err(AppError::forbidden(
        "admin_required",
        "Internal admin access is required",
    ))
}

pub async fn rate_limit(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    req: Request<axum::body::Body>,
    next: Next,
) -> AppResult<Response> {
    let key = client_key(&req, addr);
    let limit = state.config.rate_limit_requests_per_minute;
    let mut buckets = state.rate_limiter.buckets.lock().await;
    let now = Instant::now();
    let bucket = buckets.entry(key).or_insert(RateBucket {
        window_start: now,
        count: 0,
    });

    if now.duration_since(bucket.window_start) >= Duration::from_secs(60) {
        bucket.window_start = now;
        bucket.count = 0;
    }

    bucket.count += 1;
    if bucket.count > limit {
        return Err(AppError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limited",
            "Too many requests",
        ));
    }

    drop(buckets);
    Ok(next.run(req).await)
}

pub async fn idempotency(
    State(state): State<AppState>,
    req: Request<axum::body::Body>,
    next: Next,
) -> AppResult<Response> {
    if !matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    ) {
        return Ok(next.run(req).await);
    }

    let Some(key) = req
        .headers()
        .get("Idempotency-Key")
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.trim().is_empty())
        .map(str::to_owned)
    else {
        return Ok(next.run(req).await);
    };

    let fingerprint = format!("{}:{}:{key}", req.method(), req.uri().path());
    let fingerprint_hash = utils::sha256_hex(&fingerprint);
    let now = Instant::now();
    let expires_at = now + Duration::from_secs(24 * 60 * 60);

    let mut keys = state.idempotency.keys.lock().await;
    keys.retain(|_, expires| *expires > now);

    if keys.contains_key(&fingerprint_hash) {
        return Err(AppError::conflict(
            "duplicate_idempotency_key",
            "This idempotency key is already in use for this route",
        ));
    }

    keys.insert(fingerprint_hash, expires_at);
    drop(keys);

    Ok(next.run(req).await)
}

fn bearer_token(req: &Request<axum::body::Body>) -> AppResult<&str> {
    let header = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| {
            AppError::unauthorized("auth_required", "Authorization header is required")
        })?;

    header
        .strip_prefix("Bearer ")
        .ok_or_else(|| AppError::unauthorized("auth_required", "Bearer token is required"))
}

fn organization_id_from_path(path: &str) -> AppResult<Uuid> {
    let mut segments = path.split('/').filter(|segment| !segment.is_empty());
    while let Some(segment) = segments.next() {
        if segment == "organizations" {
            let id = segments.next().ok_or_else(|| {
                AppError::bad_request("organization_required", "Organization id is required")
            })?;
            return Uuid::parse_str(id).map_err(|_| {
                AppError::bad_request("invalid_organization_id", "Organization id must be a UUID")
            });
        }
    }

    Err(AppError::bad_request(
        "organization_required",
        "Organization id is required",
    ))
}

fn client_key(req: &Request<axum::body::Body>, addr: SocketAddr) -> String {
    req.headers()
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| addr.ip().to_string())
}

impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<AuthUser>()
            .cloned()
            .ok_or_else(|| AppError::unauthorized("auth_required", "Authentication is required"))
    }
}

impl<S> FromRequestParts<S> for TenantContext
where
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<TenantContext>()
            .cloned()
            .ok_or_else(|| {
                AppError::forbidden("tenant_required", "Organization context is required")
            })
    }
}
