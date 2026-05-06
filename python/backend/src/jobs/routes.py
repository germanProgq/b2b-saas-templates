from datetime import UTC, datetime

from fastapi import APIRouter, Depends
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
from database.models import Job, JobStatus
from database.session import get_db
from jobs.service import run_job_once

router = APIRouter()


class CreateJobRequest(ApiModel):
    type: str = Field(min_length=1)
    payload: dict = Field(default_factory=dict)
    max_attempts: int = Field(default=3, ge=1, le=25, alias="maxAttempts")
    run_at: datetime | None = Field(default=None, alias="runAt")


@router.get("")
def list_jobs(
    ctx: TenantContext = Depends(require_permission("jobs:read")),
    db: Session = Depends(get_db),
    pagination: dict = Depends(pagination_params),
) -> dict:
    total = db.scalar(select(func.count()).select_from(Job).where(Job.organization_id == ctx.organization_id))
    jobs = db.scalars(
        select(Job)
        .where(Job.organization_id == ctx.organization_id)
        .order_by(Job.created_at.desc())
        .offset(pagination["offset"])
        .limit(pagination["limit"])
    ).all()
    return paginated([model_to_dict(job) for job in jobs], total or 0, pagination["page"], pagination["page_size"])


@router.post("", status_code=201)
def create_job(
    payload: CreateJobRequest,
    ctx: TenantContext = Depends(require_permission("jobs:write")),
    db: Session = Depends(get_db),
) -> dict:
    job = Job(
        organization_id=ctx.organization_id,
        created_by_id=ctx.user_id,
        type=payload.type,
        payload=payload.payload,
        max_attempts=payload.max_attempts,
        run_at=payload.run_at or datetime.now(UTC),
    )
    db.add(job)
    db.flush()
    record_audit_log(db, ctx.organization_id, ctx.user_id, "job.create", "job", job.id)
    db.commit()
    db.refresh(job)
    record_usage(db, ctx.organization_id, ctx.user_id, "workflows_run", 1)
    return model_to_dict(job)


@router.post("/{job_id}/run")
def run_job(
    job_id: str,
    ctx: TenantContext = Depends(require_permission("jobs:write")),
    db: Session = Depends(get_db),
) -> dict:
    job = db.scalar(select(Job).where(Job.id == job_id, Job.organization_id == ctx.organization_id))
    if job is None:
        raise AppError(404, "job_not_found", "Job not found")
    if job.status == JobStatus.RUNNING:
        raise AppError(409, "job_running", "Job is already running")
    return model_to_dict(run_job_once(db, job))


@router.post("/{job_id}/retry")
def retry_job(
    job_id: str,
    ctx: TenantContext = Depends(require_permission("jobs:write")),
    db: Session = Depends(get_db),
) -> dict:
    job = db.scalar(select(Job).where(Job.id == job_id, Job.organization_id == ctx.organization_id))
    if job is None:
        raise AppError(404, "job_not_found", "Job not found")
    job.status = JobStatus.QUEUED
    job.error = None
    db.commit()
    db.refresh(job)
    return model_to_dict(job)

