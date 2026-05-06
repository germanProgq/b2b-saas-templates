import hmac
import json
from hashlib import sha256

import httpx
from sqlalchemy.orm import Session

from common.utils.crypto import sha256 as hash_secret
from database.models import Webhook, WebhookDelivery, WebhookDeliveryStatus


def create_webhook(db: Session, organization_id: str, url: str, events: list[str], secret: str | None) -> Webhook:
    webhook = Webhook(
        organization_id=organization_id,
        url=url,
        events=events,
        secret_hash=hash_secret(secret) if secret else None,
    )
    db.add(webhook)
    db.commit()
    db.refresh(webhook)
    return webhook


def queue_delivery(db: Session, organization_id: str, event_type: str, payload: dict, webhook_id: str | None = None) -> WebhookDelivery:
    delivery = WebhookDelivery(
        organization_id=organization_id,
        webhook_id=webhook_id,
        event_type=event_type,
        payload=payload,
        status=WebhookDeliveryStatus.PENDING,
    )
    db.add(delivery)
    db.commit()
    db.refresh(delivery)
    return delivery


def deliver_webhook(db: Session, webhook: Webhook, event_type: str, payload: dict) -> WebhookDelivery:
    delivery = queue_delivery(db, webhook.organization_id, event_type, payload, webhook.id)
    body = json.dumps(payload).encode("utf-8")
    headers = {"Content-Type": "application/json", "X-Webhook-Event": event_type}
    if webhook.secret_hash:
        headers["X-Webhook-Signature"] = hmac.new(webhook.secret_hash.encode(), body, sha256).hexdigest()

    try:
        response = httpx.post(webhook.url, content=body, headers=headers, timeout=10)
        delivery.status = WebhookDeliveryStatus.SUCCEEDED if response.status_code < 300 else WebhookDeliveryStatus.FAILED
        delivery.response_status = response.status_code
        delivery.response_body = response.text[:5000]
    except Exception as exc:
        delivery.status = WebhookDeliveryStatus.FAILED
        delivery.response_body = str(exc)
    finally:
        delivery.attempts += 1
        db.commit()
        db.refresh(delivery)
    return delivery

