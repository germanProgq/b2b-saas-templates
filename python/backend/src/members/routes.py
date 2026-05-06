from datetime import UTC, datetime, timedelta

from fastapi import APIRouter, Depends
from pydantic import EmailStr, Field
from sqlalchemy import func, select
from sqlalchemy.orm import Session, selectinload

from audit_logs.service import record_audit_log
from common.dependencies import TenantContext, require_permission
from common.errors.app_error import AppError
from common.middleware.usage_meter import record_usage
from common.utils.crypto import create_secret, sha256
from common.utils.pagination import paginated, pagination_params
from common.utils.serializers import model_to_dict, public_user
from common.validation.validate import ApiModel
from database.models import Email, EmailStatus, Invitation, OrganizationMember, Role
from database.session import get_db

router = APIRouter()


class InviteMemberRequest(ApiModel):
    email: EmailStr
    role_name: str = Field(default="member", alias="roleName")
    expires_in_days: int = Field(default=7, ge=1, le=90, alias="expiresInDays")


class UpdateMemberRequest(ApiModel):
    role_name: str | None = Field(default=None, alias="roleName")
    status: str | None = None


@router.get("")
def list_members(
    ctx: TenantContext = Depends(require_permission("members:read")),
    db: Session = Depends(get_db),
    pagination: dict = Depends(pagination_params),
) -> dict:
    total = db.scalar(
        select(func.count())
        .select_from(OrganizationMember)
        .where(OrganizationMember.organization_id == ctx.organization_id)
    )
    members = db.scalars(
        select(OrganizationMember)
        .options(selectinload(OrganizationMember.user), selectinload(OrganizationMember.role))
        .where(OrganizationMember.organization_id == ctx.organization_id)
        .order_by(OrganizationMember.created_at.desc())
        .offset(pagination["offset"])
        .limit(pagination["limit"])
    ).all()
    items = [
        {
            **model_to_dict(member),
            "user": public_user(member.user),
            "role": model_to_dict(member.role),
        }
        for member in members
    ]
    return paginated(items, total or 0, pagination["page"], pagination["page_size"])


@router.post("/invitations", status_code=201)
def invite_member(
    payload: InviteMemberRequest,
    ctx: TenantContext = Depends(require_permission("members:write")),
    db: Session = Depends(get_db),
) -> dict:
    role = db.scalar(select(Role).where(Role.name == payload.role_name))
    if role is None:
        raise AppError(404, "role_not_found", "Role not found")

    token = create_secret("invite")
    invitation = Invitation(
        organization_id=ctx.organization_id,
        email=payload.email.lower(),
        role_id=role.id,
        token_hash=sha256(token),
        invited_by_id=ctx.user_id,
        expires_at=datetime.now(UTC) + timedelta(days=payload.expires_in_days),
    )
    db.add(invitation)
    db.flush()
    db.add(
        Email(
            organization_id=ctx.organization_id,
            user_id=ctx.user_id,
            to=payload.email,
            subject=f"Invitation to {ctx.organization.name}",
            template="member_invite",
            payload={"token": token, "organizationId": ctx.organization_id},
            status=EmailStatus.QUEUED,
        )
    )
    record_usage(db, ctx.organization_id, ctx.user_id, "invite_sent", 1)
    record_audit_log(db, ctx.organization_id, ctx.user_id, "member.invite", "invitation", invitation.id)
    db.commit()
    db.refresh(invitation)
    response = model_to_dict(invitation)
    response["token"] = token
    return response


@router.patch("/{member_id}")
def update_member(
    member_id: str,
    payload: UpdateMemberRequest,
    ctx: TenantContext = Depends(require_permission("members:write")),
    db: Session = Depends(get_db),
) -> dict:
    member = db.scalar(
        select(OrganizationMember).where(
            OrganizationMember.id == member_id,
            OrganizationMember.organization_id == ctx.organization_id,
        )
    )
    if member is None:
        raise AppError(404, "member_not_found", "Member not found")
    if payload.role_name is not None:
        role = db.scalar(select(Role).where(Role.name == payload.role_name))
        if role is None:
            raise AppError(404, "role_not_found", "Role not found")
        member.role_id = role.id
    if payload.status is not None:
        member.status = payload.status
    record_audit_log(db, ctx.organization_id, ctx.user_id, "member.update", "organization_member", member.id)
    db.commit()
    db.refresh(member)
    return model_to_dict(member)


@router.delete("/{member_id}")
def remove_member(
    member_id: str,
    ctx: TenantContext = Depends(require_permission("members:write")),
    db: Session = Depends(get_db),
) -> dict:
    member = db.scalar(
        select(OrganizationMember).where(
            OrganizationMember.id == member_id,
            OrganizationMember.organization_id == ctx.organization_id,
        )
    )
    if member is None:
        raise AppError(404, "member_not_found", "Member not found")
    db.delete(member)
    record_audit_log(db, ctx.organization_id, ctx.user_id, "member.remove", "organization_member", member.id)
    db.commit()
    return {"deleted": True}
