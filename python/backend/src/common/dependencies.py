from dataclasses import dataclass
from datetime import UTC, datetime

import jwt
from fastapi import Depends, Header, Path, Request
from sqlalchemy import select
from sqlalchemy.orm import Session, selectinload

from common.errors.app_error import AppError
from common.utils.crypto import decode_access_token, sha256
from config.env import settings
from database.models import ApiKey, Organization, OrganizationMember, Role, User, UserStatus
from database.session import get_db


@dataclass
class ApiKeyPrincipal:
    id: str
    organization_id: str
    scopes: list[str]


@dataclass
class AuthContext:
    user: User | None = None
    api_key: ApiKeyPrincipal | None = None


@dataclass
class TenantContext:
    organization: Organization
    principal: AuthContext
    membership: OrganizationMember | None = None

    @property
    def organization_id(self) -> str:
        return self.organization.id

    @property
    def user_id(self) -> str | None:
        return self.principal.user.id if self.principal.user else None


def _bearer_token(authorization: str | None) -> str | None:
    if authorization and authorization.startswith("Bearer "):
        return authorization.removeprefix("Bearer ").strip()
    return None


def get_current_principal(
    request: Request,
    db: Session = Depends(get_db),
    authorization: str | None = Header(default=None),
    x_api_key: str | None = Header(default=None, alias="X-API-Key"),
) -> AuthContext:
    token = _bearer_token(authorization) or x_api_key
    if not token:
        return AuthContext()

    if token.startswith("sk_"):
        api_key = db.scalar(select(ApiKey).where(ApiKey.key_hash == sha256(token)))
        now = datetime.now(UTC)
        if api_key is None or api_key.revoked_at or (api_key.expires_at and api_key.expires_at < now):
            raise AppError(401, "unauthorized", "Invalid API key")
        api_key.last_used_at = now
        db.commit()
        return AuthContext(
            api_key=ApiKeyPrincipal(
                id=api_key.id,
                organization_id=api_key.organization_id,
                scopes=api_key.scopes or [],
            )
        )

    try:
        payload = decode_access_token(token)
    except jwt.PyJWTError as exc:
        raise AppError(401, "unauthorized", "Invalid session") from exc

    user_id = payload.get("sub")
    user = db.get(User, user_id)
    if user is None or user.status != UserStatus.ACTIVE:
        raise AppError(401, "unauthorized", "Invalid session")

    request.state.user_id = user.id
    return AuthContext(user=user)


def require_auth(principal: AuthContext = Depends(get_current_principal)) -> AuthContext:
    if principal.user is None and principal.api_key is None:
        raise AppError(401, "unauthorized", "Authentication required")
    return principal


def require_user(principal: AuthContext = Depends(get_current_principal)) -> AuthContext:
    if principal.user is None:
        raise AppError(401, "unauthorized", "User session required")
    return principal


def get_tenant_context(
    organization_id: str = Path(..., alias="organization_id"),
    db: Session = Depends(get_db),
    principal: AuthContext = Depends(require_auth),
) -> TenantContext:
    organization = db.get(Organization, organization_id)
    if organization is None:
        raise AppError(404, "organization_not_found", "Organization not found")

    if principal.api_key:
        if principal.api_key.organization_id != organization_id:
            raise AppError(403, "forbidden", "API key is not valid for this organization")
        return TenantContext(organization=organization, principal=principal)

    membership = db.scalar(
        select(OrganizationMember)
        .options(selectinload(OrganizationMember.role).selectinload(Role.permissions))
        .where(
            OrganizationMember.user_id == principal.user.id,
            OrganizationMember.organization_id == organization_id,
        )
    )
    if membership is None or membership.status != "active":
        raise AppError(403, "not_member", "User is not a member of this organization")

    return TenantContext(organization=organization, principal=principal, membership=membership)


def require_permission(permission: str):
    def dependency(ctx: TenantContext = Depends(get_tenant_context)) -> TenantContext:
        if ctx.principal.api_key:
            scopes = ctx.principal.api_key.scopes
            if "*" in scopes or permission in scopes:
                return ctx
            raise AppError(403, "missing_scope", f"API key is missing scope: {permission}")

        permissions = [item.key for item in (ctx.membership.role.permissions if ctx.membership else [])]
        if permission in permissions:
            return ctx
        raise AppError(403, "missing_permission", f"Missing permission: {permission}")

    return dependency


def require_admin(principal: AuthContext = Depends(require_user)) -> AuthContext:
    email = principal.user.email.lower()
    if email not in settings.admin_email_list:
        raise AppError(403, "admin_required", "Admin access required")
    return principal
