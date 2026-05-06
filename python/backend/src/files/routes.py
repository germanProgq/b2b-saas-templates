from fastapi import APIRouter, Depends, File as FastAPIFile, UploadFile
from fastapi.responses import FileResponse
from pydantic import Field
from sqlalchemy import func, select
from sqlalchemy.orm import Session

from audit_logs.service import record_audit_log
from common.dependencies import TenantContext, require_permission
from common.errors.app_error import AppError
from common.middleware.usage_meter import record_usage
from common.utils.pagination import paginated, pagination_params
from common.utils.serializers import model_to_dict
from common.validation.validate import ApiModel
from database.models import DocumentChunk, File
from database.session import get_db
from files.storage import LocalStorageDriver, storage_driver

router = APIRouter()


class CreateDocumentChunkRequest(ApiModel):
    chunk_text: str = Field(min_length=1, alias="chunkText")
    embedding: list[float] | None = None
    metadata: dict | None = None


@router.get("")
def list_files(
    ctx: TenantContext = Depends(require_permission("files:read")),
    db: Session = Depends(get_db),
    pagination: dict = Depends(pagination_params),
) -> dict:
    total = db.scalar(select(func.count()).select_from(File).where(File.organization_id == ctx.organization_id))
    files = db.scalars(
        select(File)
        .where(File.organization_id == ctx.organization_id)
        .order_by(File.created_at.desc())
        .offset(pagination["offset"])
        .limit(pagination["limit"])
    ).all()
    return paginated([model_to_dict(file) for file in files], total or 0, pagination["page"], pagination["page_size"])


@router.post("", status_code=201)
async def upload_file(
    upload: UploadFile = FastAPIFile(...),
    ctx: TenantContext = Depends(require_permission("files:write")),
    db: Session = Depends(get_db),
) -> dict:
    content = await upload.read()
    storage_driver_name, storage_key = storage_driver.put(ctx.organization_id, upload.filename or "upload", content)
    file = File(
        organization_id=ctx.organization_id,
        uploaded_by_id=ctx.user_id,
        filename=upload.filename or "upload",
        mime_type=upload.content_type or "application/octet-stream",
        size_bytes=len(content),
        storage_driver=storage_driver_name,
        storage_key=storage_key,
    )
    db.add(file)
    db.flush()
    record_audit_log(db, ctx.organization_id, ctx.user_id, "file.upload", "file", file.id)
    db.commit()
    db.refresh(file)
    record_usage(db, ctx.organization_id, ctx.user_id, "files_processed", 1)
    record_usage(db, ctx.organization_id, ctx.user_id, "storage_bytes", len(content))
    return model_to_dict(file)


@router.get("/{file_id}")
def get_file(
    file_id: str,
    ctx: TenantContext = Depends(require_permission("files:read")),
    db: Session = Depends(get_db),
) -> dict:
    file = db.scalar(select(File).where(File.id == file_id, File.organization_id == ctx.organization_id))
    if file is None:
        raise AppError(404, "file_not_found", "File not found")
    return model_to_dict(file)


@router.get("/{file_id}/signed-url")
def get_signed_url(
    file_id: str,
    ctx: TenantContext = Depends(require_permission("files:read")),
    db: Session = Depends(get_db),
) -> dict:
    file = db.scalar(select(File).where(File.id == file_id, File.organization_id == ctx.organization_id))
    if file is None:
        raise AppError(404, "file_not_found", "File not found")
    return {"url": storage_driver.signed_url(file)}


@router.get("/{file_id}/download")
def download_file(
    file_id: str,
    ctx: TenantContext = Depends(require_permission("files:read")),
    db: Session = Depends(get_db),
) -> FileResponse:
    file = db.scalar(select(File).where(File.id == file_id, File.organization_id == ctx.organization_id))
    if file is None:
        raise AppError(404, "file_not_found", "File not found")
    if not isinstance(storage_driver, LocalStorageDriver):
        raise AppError(501, "download_not_implemented", "Direct download is only implemented for local storage")
    path = storage_driver.local_path(file)
    if not path.exists():
        raise AppError(404, "file_missing", "Stored file is missing")
    return FileResponse(path, media_type=file.mime_type, filename=file.filename)


@router.get("/{file_id}/chunks")
def list_document_chunks(
    file_id: str,
    ctx: TenantContext = Depends(require_permission("files:read")),
    db: Session = Depends(get_db),
) -> dict:
    chunks = db.scalars(
        select(DocumentChunk).where(
            DocumentChunk.file_id == file_id,
            DocumentChunk.organization_id == ctx.organization_id,
        )
    ).all()
    return {"items": [model_to_dict(chunk) for chunk in chunks]}


@router.post("/{file_id}/chunks", status_code=201)
def create_document_chunk(
    file_id: str,
    payload: CreateDocumentChunkRequest,
    ctx: TenantContext = Depends(require_permission("files:write")),
    db: Session = Depends(get_db),
) -> dict:
    file = db.scalar(select(File).where(File.id == file_id, File.organization_id == ctx.organization_id))
    if file is None:
        raise AppError(404, "file_not_found", "File not found")
    chunk = DocumentChunk(
        file_id=file_id,
        organization_id=ctx.organization_id,
        chunk_text=payload.chunk_text,
        embedding=payload.embedding,
        metadata_=payload.metadata,
    )
    db.add(chunk)
    db.flush()
    record_audit_log(db, ctx.organization_id, ctx.user_id, "document_chunk.create", "document_chunk", chunk.id)
    db.commit()
    db.refresh(chunk)
    return model_to_dict(chunk)

