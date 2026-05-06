use crate::{
    common::{
        errors::{validation_error, AppError, AppResult},
        middleware::{require_permission, AuthUser, TenantContext},
        utils,
        validation::{Validate, ValidatedJson},
    },
    state::AppState,
};
use axum::{extract::State, middleware, routing::get, Json, Router};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Serialize)]
struct MemberView {
    id: Uuid,
    user_id: Uuid,
    email: String,
    name: Option<String>,
    role: String,
    status: String,
    created_at: chrono::DateTime<Utc>,
}

#[derive(Debug, Serialize)]
struct InvitationView {
    id: Uuid,
    email: String,
    role: String,
    accepted_at: Option<chrono::DateTime<Utc>>,
    expires_at: chrono::DateTime<Utc>,
    created_at: chrono::DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
struct InviteRequest {
    email: String,
    role: String,
}

impl Validate for InviteRequest {
    fn validate(&self) -> AppResult<()> {
        if !self.email.contains('@') {
            return Err(validation_error("email", "must be a valid email"));
        }
        if !matches!(self.role.as_str(), "owner" | "admin" | "member" | "viewer") {
            return Err(validation_error(
                "role",
                "must be owner, admin, member, or viewer",
            ));
        }
        Ok(())
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list))
        .route("/invitations", get(list_invitations).post(invite))
        .route_layer(middleware::from_fn(|req, next| {
            require_permission("members:read", req, next)
        }))
}

async fn list(
    State(state): State<AppState>,
    tenant: TenantContext,
) -> AppResult<Json<Vec<MemberView>>> {
    let rows = sqlx::query(
        r#"
        SELECT om.id, om.user_id, u.email, u.name, r.name AS role, om.status, om.created_at
        FROM organization_members om
        JOIN users u ON u.id = om.user_id
        JOIN roles r ON r.id = om.role_id
        WHERE om.organization_id = $1
        ORDER BY u.email
        "#,
    )
    .bind(tenant.organization_id)
    .fetch_all(&state.db)
    .await?;

    rows.iter()
        .map(|row| {
            Ok(MemberView {
                id: row.try_get("id")?,
                user_id: row.try_get("user_id")?,
                email: row.try_get("email")?,
                name: row.try_get("name")?,
                role: row.try_get("role")?,
                status: row.try_get("status")?,
                created_at: row.try_get("created_at")?,
            })
        })
        .collect::<AppResult<Vec<_>>>()
        .map(Json)
}

async fn list_invitations(
    State(state): State<AppState>,
    tenant: TenantContext,
) -> AppResult<Json<Vec<InvitationView>>> {
    let rows = sqlx::query(
        r#"
        SELECT i.id, i.email, r.name AS role, i.accepted_at, i.expires_at, i.created_at
        FROM invitations i
        JOIN roles r ON r.id = i.role_id
        WHERE i.organization_id = $1
        ORDER BY i.created_at DESC
        "#,
    )
    .bind(tenant.organization_id)
    .fetch_all(&state.db)
    .await?;

    rows.iter()
        .map(|row| {
            Ok(InvitationView {
                id: row.try_get("id")?,
                email: row.try_get("email")?,
                role: row.try_get("role")?,
                accepted_at: row.try_get("accepted_at")?,
                expires_at: row.try_get("expires_at")?,
                created_at: row.try_get("created_at")?,
            })
        })
        .collect::<AppResult<Vec<_>>>()
        .map(Json)
}

async fn invite(
    State(state): State<AppState>,
    tenant: TenantContext,
    auth_user: AuthUser,
    ValidatedJson(input): ValidatedJson<InviteRequest>,
) -> AppResult<Json<Value>> {
    if !tenant.permissions.contains("members:write") {
        return Err(AppError::forbidden(
            "permission_denied",
            "Missing permission members:write",
        ));
    }

    let role_id = sqlx::query_scalar::<_, Uuid>("SELECT id FROM roles WHERE name = $1")
        .bind(&input.role)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::bad_request("invalid_role", "Role does not exist"))?;

    let token = utils::generate_token("invite");
    let token_hash = utils::sha256_hex(&token);
    let expires_at = Utc::now() + Duration::days(14);

    let row = sqlx::query(
        r#"
        INSERT INTO invitations (organization_id, email, role_id, token_hash, invited_by_id, expires_at)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id
        "#,
    )
    .bind(tenant.organization_id)
    .bind(input.email.trim().to_lowercase())
    .bind(role_id)
    .bind(token_hash)
    .bind(auth_user.id)
    .bind(expires_at)
    .fetch_one(&state.db)
    .await?;

    let invitation_id: Uuid = row.try_get("id")?;

    sqlx::query(
        r#"
        INSERT INTO emails (organization_id, user_id, "to", subject, template, payload)
        VALUES ($1, $2, $3, 'You are invited', 'invite', $4)
        "#,
    )
    .bind(tenant.organization_id)
    .bind(auth_user.id)
    .bind(&input.email)
    .bind(json!({ "invitation_id": invitation_id, "token": token }))
    .execute(&state.db)
    .await?;

    crate::audit_logs::record(
        &state,
        &tenant,
        Some(&auth_user),
        "member.invite",
        "invitation",
        Some(invitation_id),
        None,
    )
    .await?;

    Ok(Json(json!({ "id": invitation_id, "token": token })))
}
