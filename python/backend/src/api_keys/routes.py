from datetime import UTC, datetime

from fastapi import APIRouter, Depends
from pydantic import Field
from sqlalchemy import func, select
from sqlalchemy.orm import Session

from api_keys.service import create_api_key
from audit_logs.service import record_audit_log
from common.dependencies import TenantContext, require_permission
from common.errors.app_error import AppError
from common.utils.pagination import paginated, pagination_params
from common.utils.serializers import model_to_dict
from common.validation.validate import ApiModel
from database.models import ApiKey
from database.session import get_db

router = APIRouter()


class CreateApiKeyRequest(ApiModel):
    name: str = Field(min_length=1)
    scopes: list[str] = Field(default_factory=lambda: ["*"])
    expires_at: datetime | None = Field(default=None, alias="expiresAt")


@router.get("")
def list_api_keys(
    ctx: TenantContext = Depends(require_permission("api_keys:read")),
    db: Session = Depends(get_db),
    pagination: dict = Depends(pagination_params),
) -> dict:
    total = db.scalar(select(func.count()).select_from(ApiKey).where(ApiKey.organization_id == ctx.organization_id))
    keys = db.scalars(
        select(ApiKey)
        .where(ApiKey.organization_id == ctx.organization_id)
        .order_by(ApiKey.created_at.desc())
        .offset(pagination["offset"])
        .limit(pagination["limit"])
    ).all()
    items = []
    for key in keys:
        item = model_to_dict(key, exclude={"key_hash"})
        items.append(item)
    return paginated(items, total or 0, pagination["page"], pagination["page_size"])


@router.post("", status_code=201)
def create_key(
    payload: CreateApiKeyRequest,
    ctx: TenantContext = Depends(require_permission("api_keys:write")),
    db: Session = Depends(get_db),
) -> dict:
    api_key, secret = create_api_key(db, ctx.organization_id, payload.name, payload.scopes, payload.expires_at)
    record_audit_log(db, ctx.organization_id, ctx.user_id, "api_key.create", "api_key", api_key.id)
    db.commit()
    item = model_to_dict(api_key, exclude={"key_hash"})
    item["key"] = secret
    return item


@router.delete("/{api_key_id}")
def revoke_key(
    api_key_id: str,
    ctx: TenantContext = Depends(require_permission("api_keys:write")),
    db: Session = Depends(get_db),
) -> dict:
    api_key = db.scalar(select(ApiKey).where(ApiKey.id == api_key_id, ApiKey.organization_id == ctx.organization_id))
    if api_key is None:
        raise AppError(404, "api_key_not_found", "API key not found")
    api_key.revoked_at = datetime.now(UTC)
    record_audit_log(db, ctx.organization_id, ctx.user_id, "api_key.revoke", "api_key", api_key.id)
    db.commit()
    return {"revoked": True}
