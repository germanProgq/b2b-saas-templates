from sqlalchemy.orm import Session

from database.models import UsageEvent


def record_usage(
    db: Session,
    organization_id: str,
    user_id: str | None,
    event_type: str,
    quantity: int,
    metadata: dict | None = None,
) -> UsageEvent:
    event = UsageEvent(
        organization_id=organization_id,
        user_id=user_id,
        event_type=event_type,
        quantity=quantity,
        metadata_=metadata,
    )
    db.add(event)
    db.commit()
    db.refresh(event)
    return event

