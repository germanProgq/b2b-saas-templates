from fastapi import APIRouter, Request
from sqlalchemy import select

from config.env import settings
from database.models import Subscription, SubscriptionStatus
from database.session import SessionLocal

router = APIRouter()


@router.post("")
async def stripe_webhook(request: Request) -> dict:
    body = await request.body()
    signature = request.headers.get("stripe-signature")

    if settings.stripe_secret_key and settings.stripe_webhook_secret:
        import stripe

        stripe.api_key = settings.stripe_secret_key
        event = stripe.Webhook.construct_event(body, signature, settings.stripe_webhook_secret)
    else:
        event = await request.json()

    event_type = event.get("type")
    data = event.get("data", {}).get("object", {})

    if event_type in {"customer.subscription.created", "customer.subscription.updated"}:
        subscription_id = data.get("id")
        db = SessionLocal()
        try:
            subscription = db.scalar(
                select(Subscription).where(Subscription.stripe_subscription_id == subscription_id)
            )
            if subscription:
                subscription.status = SubscriptionStatus(data.get("status", "INCOMPLETE").upper())
                db.commit()
        finally:
            db.close()

    return {"received": True}

