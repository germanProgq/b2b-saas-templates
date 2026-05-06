use crate::{
    common::{
        errors::{validation_error, AppError, AppResult},
        middleware::{sign_jwt, AuthUser},
        utils,
        validation::{Validate, ValidatedJson},
    },
    state::AppState,
};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{extract::State, middleware, routing::get, routing::post, Json, Router};
use chrono::Utc;
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{PgPool, Row};
use uuid::Uuid;

#[derive(Debug, Serialize)]
pub struct PublicUser {
    pub id: Uuid,
    pub email: String,
    pub name: Option<String>,
    pub status: String,
    pub preferences: Option<Value>,
    pub last_login_at: Option<chrono::DateTime<Utc>>,
    pub email_verified_at: Option<chrono::DateTime<Utc>>,
    pub created_at: chrono::DateTime<Utc>,
    pub updated_at: chrono::DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct PublicOrganization {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub status: String,
    pub metadata: Option<Value>,
    pub created_at: chrono::DateTime<Utc>,
    pub updated_at: chrono::DateTime<Utc>,
}

#[derive(Debug, Serialize)]
struct AuthResponse {
    user: PublicUser,
    organization: Option<PublicOrganization>,
    token: String,
}

#[derive(Debug, Serialize)]
struct SessionResponse {
    user: PublicUser,
    memberships: Vec<Value>,
}

#[derive(Debug, Deserialize)]
struct SignupRequest {
    email: String,
    password: String,
    name: Option<String>,
    organization_name: String,
}

#[derive(Debug, Deserialize)]
struct LoginRequest {
    email: String,
    password: String,
}

#[derive(Debug, Deserialize)]
struct EmailRequest {
    email: String,
}

impl Validate for SignupRequest {
    fn validate(&self) -> AppResult<()> {
        if !self.email.contains('@') {
            return Err(validation_error("email", "must be a valid email"));
        }
        if self.password.len() < 8 {
            return Err(validation_error(
                "password",
                "must be at least 8 characters",
            ));
        }
        if self.organization_name.trim().is_empty() {
            return Err(validation_error("organization_name", "is required"));
        }
        Ok(())
    }
}

impl Validate for LoginRequest {
    fn validate(&self) -> AppResult<()> {
        if self.email.trim().is_empty() || self.password.is_empty() {
            return Err(validation_error(
                "credentials",
                "email and password are required",
            ));
        }
        Ok(())
    }
}

impl Validate for EmailRequest {
    fn validate(&self) -> AppResult<()> {
        if !self.email.contains('@') {
            return Err(validation_error("email", "must be a valid email"));
        }
        Ok(())
    }
}

pub fn routes(state: AppState) -> Router<AppState> {
    let protected = Router::new()
        .route("/session", get(session))
        .route(
            "/email-verification/request",
            post(request_email_verification),
        )
        .route_layer(middleware::from_fn_with_state(
            state,
            crate::common::middleware::require_auth,
        ));

    Router::new()
        .route("/signup", post(signup))
        .route("/login", post(login))
        .route("/password-reset/request", post(request_password_reset))
        .merge(protected)
}

async fn signup(
    State(state): State<AppState>,
    ValidatedJson(input): ValidatedJson<SignupRequest>,
) -> AppResult<Json<AuthResponse>> {
    let email = input.email.trim().to_lowercase();
    let existing = sqlx::query_scalar::<_, Uuid>("SELECT id FROM users WHERE email = $1")
        .bind(&email)
        .fetch_optional(&state.db)
        .await?;

    if existing.is_some() {
        return Err(AppError::conflict(
            "email_in_use",
            "A user with this email already exists",
        ));
    }

    let owner_role_id = sqlx::query_scalar::<_, Uuid>("SELECT id FROM roles WHERE name = 'owner'")
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::internal("roles_not_seeded", "Default roles are missing"))?;

    let slug = unique_organization_slug(&state.db, &input.organization_name).await?;
    let password_hash = hash_password(&input.password)?;
    let mut tx = state.db.begin().await?;

    let user_row = sqlx::query(
        r#"
        INSERT INTO users (email, password_hash, name)
        VALUES ($1, $2, $3)
        RETURNING id, email, name, status, preferences, last_login_at, email_verified_at, created_at, updated_at
        "#,
    )
    .bind(&email)
    .bind(password_hash)
    .bind(input.name.as_deref())
    .fetch_one(&mut *tx)
    .await?;

    let organization_row = sqlx::query(
        r#"
        INSERT INTO organizations (name, slug)
        VALUES ($1, $2)
        RETURNING id, name, slug, status, metadata, created_at, updated_at
        "#,
    )
    .bind(&input.organization_name)
    .bind(slug)
    .fetch_one(&mut *tx)
    .await?;

    let user = public_user_from_row(&user_row)?;
    let organization = public_organization_from_row(&organization_row)?;

    sqlx::query(
        r#"
        INSERT INTO organization_members (user_id, organization_id, role_id)
        VALUES ($1, $2, $3)
        "#,
    )
    .bind(user.id)
    .bind(organization.id)
    .bind(owner_role_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO audit_logs (organization_id, user_id, action, entity_type, entity_id)
        VALUES ($1, $2, 'auth.signup', 'organization', $1)
        "#,
    )
    .bind(organization.id)
    .bind(user.id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    let token = sign_jwt(
        &AuthUser {
            id: user.id,
            email: user.email.clone(),
        },
        &state,
    )?;

    Ok(Json(AuthResponse {
        user,
        organization: Some(organization),
        token,
    }))
}

async fn login(
    State(state): State<AppState>,
    ValidatedJson(input): ValidatedJson<LoginRequest>,
) -> AppResult<Json<AuthResponse>> {
    let row = sqlx::query(
        r#"
        SELECT id, email, password_hash, name, status, preferences, last_login_at, email_verified_at, created_at, updated_at
        FROM users
        WHERE email = $1
        "#,
    )
    .bind(input.email.trim().to_lowercase())
    .fetch_optional(&state.db)
    .await?;

    let Some(row) = row else {
        return Err(invalid_credentials());
    };

    let status: String = row.try_get("status")?;
    let password_hash: Option<String> = row.try_get("password_hash")?;
    let Some(password_hash) = password_hash else {
        return Err(invalid_credentials());
    };

    if status != "ACTIVE" || !verify_password(&input.password, &password_hash)? {
        return Err(invalid_credentials());
    }

    let user_id: Uuid = row.try_get("id")?;
    let updated = sqlx::query(
        r#"
        UPDATE users
        SET last_login_at = now()
        WHERE id = $1
        RETURNING id, email, name, status, preferences, last_login_at, email_verified_at, created_at, updated_at
        "#,
    )
    .bind(user_id)
    .fetch_one(&state.db)
    .await?;

    let user = public_user_from_row(&updated)?;
    let token = sign_jwt(
        &AuthUser {
            id: user.id,
            email: user.email.clone(),
        },
        &state,
    )?;

    Ok(Json(AuthResponse {
        user,
        organization: None,
        token,
    }))
}

async fn session(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<SessionResponse>> {
    let user_row = sqlx::query(
        r#"
        SELECT id, email, name, status, preferences, last_login_at, email_verified_at, created_at, updated_at
        FROM users
        WHERE id = $1
        "#,
    )
    .bind(auth_user.id)
    .fetch_one(&state.db)
    .await?;

    let membership_rows = sqlx::query(
        r#"
        SELECT om.id, om.organization_id, o.name AS organization_name, o.slug, r.name AS role
        FROM organization_members om
        JOIN organizations o ON o.id = om.organization_id
        JOIN roles r ON r.id = om.role_id
        WHERE om.user_id = $1 AND om.status = 'active'
        ORDER BY o.name
        "#,
    )
    .bind(auth_user.id)
    .fetch_all(&state.db)
    .await?;

    let memberships = membership_rows
        .into_iter()
        .map(|row| {
            json!({
                "id": row.try_get::<Uuid, _>("id").ok(),
                "organization_id": row.try_get::<Uuid, _>("organization_id").ok(),
                "organization_name": row.try_get::<String, _>("organization_name").ok(),
                "slug": row.try_get::<String, _>("slug").ok(),
                "role": row.try_get::<String, _>("role").ok(),
            })
        })
        .collect();

    Ok(Json(SessionResponse {
        user: public_user_from_row(&user_row)?,
        memberships,
    }))
}

async fn request_password_reset(
    State(state): State<AppState>,
    ValidatedJson(input): ValidatedJson<EmailRequest>,
) -> AppResult<Json<Value>> {
    let email = input.email.trim().to_lowercase();
    if let Some(user_id) = sqlx::query_scalar::<_, Uuid>("SELECT id FROM users WHERE email = $1")
        .bind(&email)
        .fetch_optional(&state.db)
        .await?
    {
        sqlx::query(
            r#"
            INSERT INTO emails (user_id, "to", subject, template, payload)
            VALUES ($1, $2, 'Reset your password', 'password_reset', $3)
            "#,
        )
        .bind(user_id)
        .bind(&email)
        .bind(json!({ "token": utils::generate_token("reset") }))
        .execute(&state.db)
        .await?;
    }

    Ok(Json(json!({ "ok": true })))
}

async fn request_email_verification(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<Value>> {
    sqlx::query(
        r#"
        INSERT INTO emails (user_id, "to", subject, template, payload)
        VALUES ($1, $2, 'Verify your email', 'email_verification', $3)
        "#,
    )
    .bind(auth_user.id)
    .bind(&auth_user.email)
    .bind(json!({ "token": utils::generate_token("verify") }))
    .execute(&state.db)
    .await?;

    Ok(Json(json!({ "ok": true })))
}

pub fn public_user_from_row(row: &sqlx::postgres::PgRow) -> AppResult<PublicUser> {
    Ok(PublicUser {
        id: row.try_get("id")?,
        email: row.try_get("email")?,
        name: row.try_get("name")?,
        status: row.try_get("status")?,
        preferences: row.try_get("preferences")?,
        last_login_at: row.try_get("last_login_at")?,
        email_verified_at: row.try_get("email_verified_at")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

pub fn public_organization_from_row(row: &sqlx::postgres::PgRow) -> AppResult<PublicOrganization> {
    Ok(PublicOrganization {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        slug: row.try_get("slug")?,
        status: row.try_get("status")?,
        metadata: row.try_get("metadata")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

async fn unique_organization_slug(pool: &PgPool, name: &str) -> AppResult<String> {
    let base = {
        let slug = utils::slugify(name);
        if slug.is_empty() {
            "organization".to_string()
        } else {
            slug
        }
    };
    let mut slug = base.clone();
    let mut suffix = 1;

    while sqlx::query_scalar::<_, Uuid>("SELECT id FROM organizations WHERE slug = $1")
        .bind(&slug)
        .fetch_optional(pool)
        .await?
        .is_some()
    {
        suffix += 1;
        slug = format!("{base}-{suffix}");
    }

    Ok(slug)
}

fn hash_password(password: &str) -> AppResult<String> {
    let salt = SaltString::generate(&mut OsRng);
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)?
        .to_string())
}

fn verify_password(password: &str, password_hash: &str) -> AppResult<bool> {
    let parsed = PasswordHash::new(password_hash)?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

fn invalid_credentials() -> AppError {
    AppError::unauthorized("invalid_credentials", "Invalid email or password")
}
