from fastapi import APIRouter, Depends, Request
from pydantic import AnyHttpUrl, Field
from sqlalchemy import func, select
from sqlalchemy.orm import Session

from audit_logs.service import record_audit_log
from common.dependencies import TenantContext, require_permission
from common.errors.app_error import AppError
from common.utils.pagination import paginated, pagination_params
from common.utils.serializers import model_to_dict
from common.validation.validate import ApiModel
from database.models import Webhook, WebhookDelivery
from database.session import get_db
from webhooks.service import create_webhook, deliver_webhook, queue_delivery

router = APIRouter()


class CreateWebhookRequest(ApiModel):
    url: AnyHttpUrl
    events: list[str] = Field(default_factory=list)
    secret: str | None = None


class UpdateWebhookRequest(ApiModel):
    url: AnyHttpUrl | None = None
    events: list[str] | None = None
    is_active: bool | None = Field(default=None, alias="isActive")


class TestWebhookRequest(ApiModel):
    event_type: str = Field(default="test.event", alias="eventType")
    payload: dict = Field(default_factory=lambda: {"ok": True})


@router.get("")
def list_webhooks(
    ctx: TenantContext = Depends(require_permission("webhooks:read")),
    db: Session = Depends(get_db),
    pagination: dict = Depends(pagination_params),
) -> dict:
    total = db.scalar(select(func.count()).select_from(Webhook).where(Webhook.organization_id == ctx.organization_id))
    webhooks = db.scalars(
        select(Webhook)
        .where(Webhook.organization_id == ctx.organization_id)
        .order_by(Webhook.created_at.desc())
        .offset(pagination["offset"])
        .limit(pagination["limit"])
    ).all()
    return paginated([model_to_dict(webhook, exclude={"secret_hash"}) for webhook in webhooks], total or 0, pagination["page"], pagination["page_size"])


@router.post("", status_code=201)
def create_customer_webhook(
    payload: CreateWebhookRequest,
    ctx: TenantContext = Depends(require_permission("webhooks:write")),
    db: Session = Depends(get_db),
) -> dict:
    webhook = create_webhook(db, ctx.organization_id, str(payload.url), payload.events, payload.secret)
    record_audit_log(db, ctx.organization_id, ctx.user_id, "webhook.create", "webhook", webhook.id)
    db.commit()
    return model_to_dict(webhook, exclude={"secret_hash"})


@router.post("/inbound/{source}")
async def receive_inbound_webhook(source: str, request: Request, organization_id: str, db: Session = Depends(get_db)) -> dict:
    payload = await request.json()
    delivery = queue_delivery(db, organization_id, f"inbound.{source}", payload)
    return {"received": True, "delivery": model_to_dict(delivery)}


@router.patch("/{webhook_id}")
def update_webhook(
    webhook_id: str,
    payload: UpdateWebhookRequest,
    ctx: TenantContext = Depends(require_permission("webhooks:write")),
    db: Session = Depends(get_db),
) -> dict:
    webhook = db.scalar(select(Webhook).where(Webhook.id == webhook_id, Webhook.organization_id == ctx.organization_id))
    if webhook is None:
        raise AppError(404, "webhook_not_found", "Webhook not found")
    if payload.url is not None:
        webhook.url = str(payload.url)
    if payload.events is not None:
        webhook.events = payload.events
    if payload.is_active is not None:
        webhook.is_active = payload.is_active
    record_audit_log(db, ctx.organization_id, ctx.user_id, "webhook.update", "webhook", webhook.id)
    db.commit()
    db.refresh(webhook)
    return model_to_dict(webhook, exclude={"secret_hash"})


@router.post("/{webhook_id}/test")
def test_webhook(
    webhook_id: str,
    payload: TestWebhookRequest,
    ctx: TenantContext = Depends(require_permission("webhooks:write")),
    db: Session = Depends(get_db),
) -> dict:
    webhook = db.scalar(select(Webhook).where(Webhook.id == webhook_id, Webhook.organization_id == ctx.organization_id))
    if webhook is None:
        raise AppError(404, "webhook_not_found", "Webhook not found")
    delivery = deliver_webhook(db, webhook, payload.event_type, payload.payload)
    return model_to_dict(delivery)


@router.get("/deliveries")
def list_deliveries(
    ctx: TenantContext = Depends(require_permission("webhooks:read")),
    db: Session = Depends(get_db),
    pagination: dict = Depends(pagination_params),
) -> dict:
    total = db.scalar(
        select(func.count()).select_from(WebhookDelivery).where(WebhookDelivery.organization_id == ctx.organization_id)
    )
    deliveries = db.scalars(
        select(WebhookDelivery)
        .where(WebhookDelivery.organization_id == ctx.organization_id)
        .order_by(WebhookDelivery.created_at.desc())
        .offset(pagination["offset"])
        .limit(pagination["limit"])
    ).all()
    return paginated([model_to_dict(delivery) for delivery in deliveries], total or 0, pagination["page"], pagination["page_size"])


@router.post("/deliveries")
def create_delivery(
    payload: TestWebhookRequest,
    ctx: TenantContext = Depends(require_permission("webhooks:write")),
    db: Session = Depends(get_db),
) -> dict:
    delivery = queue_delivery(db, ctx.organization_id, payload.event_type, payload.payload)
    return model_to_dict(delivery)
