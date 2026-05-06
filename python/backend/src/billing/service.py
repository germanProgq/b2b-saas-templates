from sqlalchemy import select
from sqlalchemy.orm import Session

from config.env import settings
from database.models import Organization, Plan, Subscription


def list_plans(db: Session) -> list[Plan]:
    return list(db.scalars(select(Plan).order_by(Plan.monthly_price_usd)).all())


def get_subscription(db: Session, organization_id: str) -> Subscription | None:
    return db.scalar(select(Subscription).where(Subscription.organization_id == organization_id))


def create_checkout_session(db: Session, organization: Organization, plan_name: str) -> dict:
    plan = db.scalar(select(Plan).where(Plan.name == plan_name))
    if not settings.stripe_secret_key:
        return {"mode": "mock", "url": None, "plan": plan_name, "organizationId": organization.id}

    import stripe

    stripe.api_key = settings.stripe_secret_key
    session = stripe.checkout.Session.create(
        mode="subscription",
        success_url=f"{settings.app_url}/billing/success",
        cancel_url=f"{settings.app_url}/billing/canceled",
        customer=organization.stripe_customer_id,
        line_items=[{"price": plan.stripe_price_id, "quantity": 1}] if plan and plan.stripe_price_id else [],
        metadata={"organization_id": organization.id, "plan_name": plan_name},
    )
    return {"mode": "stripe", "url": session.url, "id": session.id}


def create_portal_session(organization: Organization) -> dict:
    if not settings.stripe_secret_key:
        return {"mode": "mock", "url": None, "organizationId": organization.id}

    import stripe

    stripe.api_key = settings.stripe_secret_key
    session = stripe.billing_portal.Session.create(
        customer=organization.stripe_customer_id,
        return_url=f"{settings.app_url}/billing",
    )
    return {"mode": "stripe", "url": session.url, "id": session.id}

