use crate::{
    auth::public_organization_from_row,
    common::{
        errors::{validation_error, AppResult},
        middleware::{require_permission, AuthUser, TenantContext},
        utils,
        validation::{Validate, ValidatedJson},
    },
    state::AppState,
};
use axum::{extract::State, middleware, routing::get, Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
struct CreateOrganizationRequest {
    name: String,
}

#[derive(Debug, Deserialize)]
struct UpdateOrganizationRequest {
    name: Option<String>,
    metadata: Option<Value>,
}

impl Validate for CreateOrganizationRequest {
    fn validate(&self) -> AppResult<()> {
        if self.name.trim().is_empty() {
            return Err(validation_error("name", "is required"));
        }
        Ok(())
    }
}

impl Validate for UpdateOrganizationRequest {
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

pub fn collection_routes() -> Router<AppState> {
    Router::new().route("/", get(list).post(create))
}

pub fn tenant_routes() -> Router<AppState> {
    Router::new()
        .route("/", get(get_current).patch(update_current))
        .route_layer(middleware::from_fn(|req, next| {
            require_permission("organization:read", req, next)
        }))
}

async fn list(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<Vec<crate::auth::PublicOrganization>>> {
    let rows = sqlx::query(
        r#"
        SELECT o.id, o.name, o.slug, o.status, o.metadata, o.created_at, o.updated_at
        FROM organizations o
        JOIN organization_members om ON om.organization_id = o.id
        WHERE om.user_id = $1 AND om.status = 'active'
        ORDER BY o.name
        "#,
    )
    .bind(auth_user.id)
    .fetch_all(&state.db)
    .await?;

    rows.iter()
        .map(public_organization_from_row)
        .collect::<AppResult<Vec<_>>>()
        .map(Json)
}

async fn create(
    State(state): State<AppState>,
    auth_user: AuthUser,
    ValidatedJson(input): ValidatedJson<CreateOrganizationRequest>,
) -> AppResult<Json<crate::auth::PublicOrganization>> {
    let owner_role_id = sqlx::query_scalar::<_, Uuid>("SELECT id FROM roles WHERE name = 'owner'")
        .fetch_one(&state.db)
        .await?;
    let slug = unique_slug(&state.db, &input.name).await?;
    let mut tx = state.db.begin().await?;

    let row = sqlx::query(
        r#"
        INSERT INTO organizations (name, slug)
        VALUES ($1, $2)
        RETURNING id, name, slug, status, metadata, created_at, updated_at
        "#,
    )
    .bind(&input.name)
    .bind(slug)
    .fetch_one(&mut *tx)
    .await?;

    let organization = public_organization_from_row(&row)?;

    sqlx::query(
        r#"
        INSERT INTO organization_members (user_id, organization_id, role_id)
        VALUES ($1, $2, $3)
        "#,
    )
    .bind(auth_user.id)
    .bind(organization.id)
    .bind(owner_role_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO audit_logs (organization_id, user_id, action, entity_type, entity_id)
        VALUES ($1, $2, 'organization.create', 'organization', $1)
        "#,
    )
    .bind(organization.id)
    .bind(auth_user.id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Json(organization))
}

async fn get_current(
    State(state): State<AppState>,
    tenant: TenantContext,
) -> AppResult<Json<crate::auth::PublicOrganization>> {
    let row = sqlx::query(
        r#"
        SELECT id, name, slug, status, metadata, created_at, updated_at
        FROM organizations
        WHERE id = $1
        "#,
    )
    .bind(tenant.organization_id)
    .fetch_one(&state.db)
    .await?;

    Ok(Json(public_organization_from_row(&row)?))
}

async fn update_current(
    State(state): State<AppState>,
    tenant: TenantContext,
    auth_user: AuthUser,
    ValidatedJson(input): ValidatedJson<UpdateOrganizationRequest>,
) -> AppResult<Json<Value>> {
    if !tenant.permissions.contains("organization:write") {
        return Err(crate::common::errors::AppError::forbidden(
            "permission_denied",
            "Missing permission organization:write",
        ));
    }

    let row = sqlx::query(
        r#"
        UPDATE organizations
        SET name = COALESCE($2, name),
            metadata = COALESCE($3, metadata)
        WHERE id = $1
        RETURNING id, name, slug, status, metadata, created_at, updated_at
        "#,
    )
    .bind(tenant.organization_id)
    .bind(input.name.as_deref())
    .bind(input.metadata)
    .fetch_one(&state.db)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO audit_logs (organization_id, user_id, action, entity_type, entity_id)
        VALUES ($1, $2, 'organization.update', 'organization', $1)
        "#,
    )
    .bind(tenant.organization_id)
    .bind(auth_user.id)
    .execute(&state.db)
    .await?;

    Ok(Json(
        json!({ "organization": public_organization_from_row(&row)? }),
    ))
}

async fn unique_slug(pool: &PgPool, name: &str) -> AppResult<String> {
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
