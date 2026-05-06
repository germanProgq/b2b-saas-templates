from sqlalchemy.orm import Session

from database.models import AuditLog


def record_audit_log(
    db: Session,
    organization_id: str,
    user_id: str | None,
    action: str,
    entity_type: str,
    entity_id: str | None = None,
    metadata: dict | None = None,
) -> AuditLog:
    audit_log = AuditLog(
        organization_id=organization_id,
        user_id=user_id,
        action=action,
        entity_type=entity_type,
        entity_id=entity_id,
        metadata_=metadata,
    )
    db.add(audit_log)
    db.flush()
    return audit_log

