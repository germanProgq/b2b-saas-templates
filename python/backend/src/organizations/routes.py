from fastapi import APIRouter, Depends
from pydantic import Field
from sqlalchemy import func, select
from sqlalchemy.orm import Session

from audit_logs.service import record_audit_log
from auth.service import _unique_organization_slug
from common.dependencies import AuthContext, TenantContext, require_permission, require_user
from common.errors.app_error import AppError
from common.utils.pagination import paginated, pagination_params
from common.utils.serializers import model_to_dict
from common.validation.validate import ApiModel
from database.models import Organization, OrganizationMember, Role
from database.session import get_db

router = APIRouter()


class CreateOrganizationRequest(ApiModel):
    name: str = Field(min_length=1)
    metadata: dict | None = None


class UpdateOrganizationRequest(ApiModel):
    name: str | None = Field(default=None, min_length=1)
    status: str | None = None
    metadata: dict | None = None


@router.get("")
def list_organizations(
    principal: AuthContext = Depends(require_user),
    db: Session = Depends(get_db),
    pagination: dict = Depends(pagination_params),
) -> dict:
    total = db.scalar(
        select(func.count())
        .select_from(OrganizationMember)
        .where(OrganizationMember.user_id == principal.user.id)
    )
    memberships = db.scalars(
        select(OrganizationMember)
        .where(OrganizationMember.user_id == principal.user.id)
        .offset(pagination["offset"])
        .limit(pagination["limit"])
    ).all()
    organization_ids = [membership.organization_id for membership in memberships]
    organizations = db.scalars(select(Organization).where(Organization.id.in_(organization_ids))).all()
    return paginated([model_to_dict(organization) for organization in organizations], total or 0, pagination["page"], pagination["page_size"])


@router.post("", status_code=201)
def create_organization(
    payload: CreateOrganizationRequest,
    principal: AuthContext = Depends(require_user),
    db: Session = Depends(get_db),
) -> dict:
    owner_role = db.scalar(select(Role).where(Role.name == "owner"))
    if owner_role is None:
        raise AppError(500, "roles_not_seeded", "Default roles are missing. Run python scripts/seed.py.")

    organization = Organization(
        name=payload.name,
        slug=_unique_organization_slug(db, payload.name),
        metadata_=payload.metadata,
    )
    db.add(organization)
    db.flush()
    db.add(
        OrganizationMember(
            user_id=principal.user.id,
            organization_id=organization.id,
            role_id=owner_role.id,
        )
    )
    record_audit_log(
        db,
        organization_id=organization.id,
        user_id=principal.user.id,
        action="organization.create",
        entity_type="organization",
        entity_id=organization.id,
    )
    db.commit()
    db.refresh(organization)
    return model_to_dict(organization)


@router.get("/{organization_id}")
def get_organization(ctx: TenantContext = Depends(require_permission("organization:read"))) -> dict:
    return model_to_dict(ctx.organization)


@router.patch("/{organization_id}")
def update_organization(
    payload: UpdateOrganizationRequest,
    ctx: TenantContext = Depends(require_permission("organization:write")),
    db: Session = Depends(get_db),
) -> dict:
    organization = ctx.organization
    if payload.name is not None:
        organization.name = payload.name
    if payload.status is not None:
        organization.status = payload.status
    if payload.metadata is not None:
        organization.metadata_ = payload.metadata
    record_audit_log(
        db,
        organization_id=organization.id,
        user_id=ctx.user_id,
        action="organization.update",
        entity_type="organization",
        entity_id=organization.id,
    )
    db.commit()
    db.refresh(organization)
    return model_to_dict(organization)
