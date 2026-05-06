from datetime import datetime

from sqlalchemy.orm import Session

from common.utils.crypto import create_secret, sha256
from database.models import ApiKey


def create_api_key(
    db: Session,
    organization_id: str,
    name: str,
    scopes: list[str],
    expires_at: datetime | None = None,
) -> tuple[ApiKey, str]:
    key = create_secret("sk")
    api_key = ApiKey(
        organization_id=organization_id,
        name=name,
        key_prefix=key[:12],
        key_hash=sha256(key),
        scopes=scopes,
        expires_at=expires_at,
    )
    db.add(api_key)
    db.commit()
    db.refresh(api_key)
    return api_key, key

