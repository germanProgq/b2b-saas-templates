from fastapi import APIRouter, Depends
from pydantic import EmailStr, Field
from sqlalchemy import func, select
from sqlalchemy.orm import Session

from audit_logs.service import record_audit_log
from common.dependencies import TenantContext, require_permission
from common.errors.app_error import AppError
from common.utils.pagination import paginated, pagination_params
from common.utils.serializers import model_to_dict
from common.validation.validate import ApiModel
from database.models import Email
from database.session import get_db
from emails.service import queue_email, send_email

router = APIRouter()


class CreateEmailRequest(ApiModel):
    to: EmailStr
    subject: str = Field(min_length=1)
    template: str = Field(min_length=1)
    payload: dict | None = None
    send_now: bool = Field(default=False, alias="sendNow")


@router.get("")
def list_emails(
    ctx: TenantContext = Depends(require_permission("emails:read")),
    db: Session = Depends(get_db),
    pagination: dict = Depends(pagination_params),
) -> dict:
    total = db.scalar(select(func.count()).select_from(Email).where(Email.organization_id == ctx.organization_id))
    emails = db.scalars(
        select(Email)
        .where(Email.organization_id == ctx.organization_id)
        .order_by(Email.created_at.desc())
        .offset(pagination["offset"])
        .limit(pagination["limit"])
    ).all()
    return paginated([model_to_dict(email) for email in emails], total or 0, pagination["page"], pagination["page_size"])


@router.post("", status_code=201)
def create_email(
    payload: CreateEmailRequest,
    ctx: TenantContext = Depends(require_permission("emails:write")),
    db: Session = Depends(get_db),
) -> dict:
    email = queue_email(
        db,
        to=payload.to,
        subject=payload.subject,
        template=payload.template,
        payload=payload.payload,
        organization_id=ctx.organization_id,
        user_id=ctx.user_id,
    )
    if payload.send_now:
        email = send_email(db, email)
    record_audit_log(db, ctx.organization_id, ctx.user_id, "email.create", "email", email.id)
    db.commit()
    return model_to_dict(email)


@router.post("/{email_id}/send")
def send_queued_email(
    email_id: str,
    ctx: TenantContext = Depends(require_permission("emails:write")),
    db: Session = Depends(get_db),
) -> dict:
    email = db.scalar(select(Email).where(Email.id == email_id, Email.organization_id == ctx.organization_id))
    if email is None:
        raise AppError(404, "email_not_found", "Email not found")
    return model_to_dict(send_email(db, email))

