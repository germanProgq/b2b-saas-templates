from dataclasses import asdict

from fastapi import APIRouter, Depends, File, UploadFile
from pydantic import Field
from sqlalchemy.orm import Session

from ai.service import ai_service
from ai.types import AIContext
from common.dependencies import TenantContext, require_permission
from common.validation.validate import ApiModel
from database.session import get_db

router = APIRouter()


class GenerateTextRequest(ApiModel):
    prompt: str = Field(min_length=1)
    system_prompt: str | None = Field(default=None, alias="systemPrompt")
    model: str | None = None
    temperature: float | None = None
    metadata: dict | None = None


class GenerateJsonRequest(GenerateTextRequest):
    output_schema: dict | None = Field(default=None, alias="outputSchema")


class EmbedRequest(ApiModel):
    text: str = Field(min_length=1)
    model: str | None = None
    metadata: dict | None = None


@router.post("/generate-text")
def generate_text(
    payload: GenerateTextRequest,
    ctx: TenantContext = Depends(require_permission("ai:run")),
    db: Session = Depends(get_db),
) -> dict:
    result = ai_service.generate_text(
        db,
        AIContext(ctx.organization_id, ctx.user_id),
        prompt=payload.prompt,
        system_prompt=payload.system_prompt,
        model=payload.model,
        temperature=payload.temperature,
        metadata=payload.metadata,
    )
    return asdict(result)


@router.post("/generate-json")
def generate_json(
    payload: GenerateJsonRequest,
    ctx: TenantContext = Depends(require_permission("ai:run")),
    db: Session = Depends(get_db),
) -> dict:
    result = ai_service.generate_json(
        db,
        AIContext(ctx.organization_id, ctx.user_id),
        prompt=payload.prompt,
        system_prompt=payload.system_prompt,
        output_schema=payload.output_schema,
        model=payload.model,
        temperature=payload.temperature,
        metadata=payload.metadata,
    )
    return asdict(result)


@router.post("/embed")
def embed(
    payload: EmbedRequest,
    ctx: TenantContext = Depends(require_permission("ai:run")),
    db: Session = Depends(get_db),
) -> dict:
    result = ai_service.embed(
        db,
        AIContext(ctx.organization_id, ctx.user_id),
        text=payload.text,
        model=payload.model,
        metadata=payload.metadata,
    )
    return asdict(result)


@router.post("/transcribe")
async def transcribe(
    upload: UploadFile = File(...),
    model: str | None = None,
    ctx: TenantContext = Depends(require_permission("ai:run")),
    db: Session = Depends(get_db),
) -> dict:
    result = ai_service.transcribe(
        db,
        AIContext(ctx.organization_id, ctx.user_id),
        audio=await upload.read(),
        filename=upload.filename or "audio",
        mime_type=upload.content_type or "application/octet-stream",
        model=model,
    )
    return asdict(result)

