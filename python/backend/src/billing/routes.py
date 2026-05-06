from fastapi import APIRouter, Depends
from pydantic import Field
from sqlalchemy.orm import Session

from billing.service import create_checkout_session, create_portal_session, get_subscription, list_plans
from common.dependencies import TenantContext, require_permission
from common.utils.serializers import model_to_dict
from common.validation.validate import ApiModel
from database.session import get_db

router = APIRouter()


class CheckoutRequest(ApiModel):
    plan_name: str = Field(min_length=1, alias="planName")


@router.get("/plans")
def plans(db: Session = Depends(get_db), _ctx: TenantContext = Depends(require_permission("billing:read"))) -> dict:
    return {"items": [model_to_dict(plan) for plan in list_plans(db)]}


@router.get("/subscription")
def subscription(ctx: TenantContext = Depends(require_permission("billing:read")), db: Session = Depends(get_db)) -> dict:
    subscription = get_subscription(db, ctx.organization_id)
    return {"subscription": model_to_dict(subscription) if subscription else None}


@router.post("/checkout-session")
def checkout_session(
    payload: CheckoutRequest,
    ctx: TenantContext = Depends(require_permission("billing:write")),
    db: Session = Depends(get_db),
) -> dict:
    return create_checkout_session(db, ctx.organization, payload.plan_name)


@router.post("/portal-session")
def portal_session(ctx: TenantContext = Depends(require_permission("billing:write"))) -> dict:
    return create_portal_session(ctx.organization)

