from fastapi import APIRouter, Depends
from sqlalchemy import func, select
from sqlalchemy.orm import Session

from common.dependencies import TenantContext, require_permission
from common.utils.pagination import paginated, pagination_params
from common.utils.serializers import model_to_dict
from database.models import AuditLog
from database.session import get_db

router = APIRouter()


@router.get("")
def list_audit_logs(
    ctx: TenantContext = Depends(require_permission("audit_logs:read")),
    db: Session = Depends(get_db),
    pagination: dict = Depends(pagination_params),
) -> dict:
    total = db.scalar(select(func.count()).select_from(AuditLog).where(AuditLog.organization_id == ctx.organization_id))
    audit_logs = db.scalars(
        select(AuditLog)
        .where(AuditLog.organization_id == ctx.organization_id)
        .order_by(AuditLog.created_at.desc())
        .offset(pagination["offset"])
        .limit(pagination["limit"])
    ).all()
    return paginated([model_to_dict(log) for log in audit_logs], total or 0, pagination["page"], pagination["page_size"])

