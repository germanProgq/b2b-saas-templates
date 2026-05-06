from fastapi import APIRouter, Depends
from pydantic import Field
from sqlalchemy import func, select
from sqlalchemy.orm import Session

from common.dependencies import TenantContext, require_permission
from common.middleware.usage_meter import record_usage
from common.utils.pagination import paginated, pagination_params
from common.utils.serializers import model_to_dict
from common.validation.validate import ApiModel
from database.models import UsageEvent
from database.session import get_db

router = APIRouter()


class UsageEventRequest(ApiModel):
    event_type: str = Field(min_length=1, alias="eventType")
    quantity: int = Field(ge=1)
    metadata: dict | None = None


@router.get("")
def list_usage_events(
    ctx: TenantContext = Depends(require_permission("usage:read")),
    db: Session = Depends(get_db),
    pagination: dict = Depends(pagination_params),
) -> dict:
    total = db.scalar(
        select(func.count()).select_from(UsageEvent).where(UsageEvent.organization_id == ctx.organization_id)
    )
    events = db.scalars(
        select(UsageEvent)
        .where(UsageEvent.organization_id == ctx.organization_id)
        .order_by(UsageEvent.created_at.desc())
        .offset(pagination["offset"])
        .limit(pagination["limit"])
    ).all()
    summary_rows = db.execute(
        select(UsageEvent.event_type, func.sum(UsageEvent.quantity), func.count())
        .where(UsageEvent.organization_id == ctx.organization_id)
        .group_by(UsageEvent.event_type)
    ).all()
    return {
        **paginated([model_to_dict(event) for event in events], total or 0, pagination["page"], pagination["page_size"]),
        "summary": [
            {"eventType": event_type, "quantity": int(quantity or 0), "count": count}
            for event_type, quantity, count in summary_rows
        ],
    }


@router.post("", status_code=201)
def create_usage_event(
    payload: UsageEventRequest,
    ctx: TenantContext = Depends(require_permission("usage:write")),
    db: Session = Depends(get_db),
) -> dict:
    event = record_usage(
        db,
        organization_id=ctx.organization_id,
        user_id=ctx.user_id,
        event_type=payload.event_type,
        quantity=payload.quantity,
        metadata=payload.metadata,
    )
    return model_to_dict(event)

