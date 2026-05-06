from fastapi import APIRouter, Depends
from pydantic import Field
from sqlalchemy import func, select, update
from sqlalchemy.orm import Session

from audit_logs.service import record_audit_log
from common.dependencies import TenantContext, require_permission
from common.errors.app_error import AppError
from common.utils.pagination import paginated, pagination_params
from common.utils.serializers import model_to_dict
from common.validation.validate import ApiModel
from database.models import Prompt, PromptVersion
from database.session import get_db

router = APIRouter()


class CreatePromptRequest(ApiModel):
    name: str = Field(min_length=1)
    description: str | None = None


class CreatePromptVersionRequest(ApiModel):
    name: str = Field(min_length=1)
    model: str = Field(min_length=1)
    system_prompt: str = Field(min_length=1, alias="systemPrompt")
    temperature: float = 0.2
    output_schema: dict | None = Field(default=None, alias="outputSchema")
    is_active: bool = Field(default=False, alias="isActive")


@router.get("")
def list_prompts(
    ctx: TenantContext = Depends(require_permission("prompts:read")),
    db: Session = Depends(get_db),
    pagination: dict = Depends(pagination_params),
) -> dict:
    total = db.scalar(select(func.count()).select_from(Prompt).where(Prompt.organization_id == ctx.organization_id))
    prompts = db.scalars(
        select(Prompt)
        .where(Prompt.organization_id == ctx.organization_id)
        .order_by(Prompt.created_at.desc())
        .offset(pagination["offset"])
        .limit(pagination["limit"])
    ).all()
    return paginated([model_to_dict(prompt) for prompt in prompts], total or 0, pagination["page"], pagination["page_size"])


@router.post("", status_code=201)
def create_prompt(
    payload: CreatePromptRequest,
    ctx: TenantContext = Depends(require_permission("prompts:write")),
    db: Session = Depends(get_db),
) -> dict:
    prompt = Prompt(organization_id=ctx.organization_id, name=payload.name, description=payload.description)
    db.add(prompt)
    db.flush()
    record_audit_log(db, ctx.organization_id, ctx.user_id, "prompt.create", "prompt", prompt.id)
    db.commit()
    db.refresh(prompt)
    return model_to_dict(prompt)


@router.get("/{prompt_id}/versions")
def list_prompt_versions(
    prompt_id: str,
    ctx: TenantContext = Depends(require_permission("prompts:read")),
    db: Session = Depends(get_db),
) -> dict:
    versions = db.scalars(
        select(PromptVersion)
        .where(PromptVersion.organization_id == ctx.organization_id, PromptVersion.prompt_id == prompt_id)
        .order_by(PromptVersion.version.desc())
    ).all()
    return {"items": [model_to_dict(version) for version in versions]}


@router.post("/{prompt_id}/versions", status_code=201)
def create_prompt_version(
    prompt_id: str,
    payload: CreatePromptVersionRequest,
    ctx: TenantContext = Depends(require_permission("prompts:write")),
    db: Session = Depends(get_db),
) -> dict:
    prompt = db.scalar(select(Prompt).where(Prompt.id == prompt_id, Prompt.organization_id == ctx.organization_id))
    if prompt is None:
        raise AppError(404, "prompt_not_found", "Prompt not found")
    latest_version = db.scalar(
        select(func.max(PromptVersion.version)).where(PromptVersion.prompt_id == prompt_id)
    ) or 0
    if payload.is_active:
        db.execute(update(PromptVersion).where(PromptVersion.prompt_id == prompt_id).values(is_active=False))
    version = PromptVersion(
        organization_id=ctx.organization_id,
        prompt_id=prompt_id,
        name=payload.name,
        version=latest_version + 1,
        model=payload.model,
        system_prompt=payload.system_prompt,
        temperature=payload.temperature,
        output_schema=payload.output_schema,
        is_active=payload.is_active,
    )
    db.add(version)
    db.flush()
    record_audit_log(db, ctx.organization_id, ctx.user_id, "prompt_version.create", "prompt_version", version.id)
    db.commit()
    db.refresh(version)
    return model_to_dict(version)


@router.patch("/versions/{version_id}/activate")
def activate_prompt_version(
    version_id: str,
    ctx: TenantContext = Depends(require_permission("prompts:write")),
    db: Session = Depends(get_db),
) -> dict:
    version = db.scalar(
        select(PromptVersion).where(
            PromptVersion.id == version_id,
            PromptVersion.organization_id == ctx.organization_id,
        )
    )
    if version is None:
        raise AppError(404, "prompt_version_not_found", "Prompt version not found")
    db.execute(update(PromptVersion).where(PromptVersion.prompt_id == version.prompt_id).values(is_active=False))
    version.is_active = True
    record_audit_log(db, ctx.organization_id, ctx.user_id, "prompt_version.activate", "prompt_version", version.id)
    db.commit()
    db.refresh(version)
    return model_to_dict(version)

