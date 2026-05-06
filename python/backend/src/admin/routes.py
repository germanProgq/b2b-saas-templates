from fastapi import APIRouter, Depends
from sqlalchemy import func, select
from sqlalchemy.orm import Session

from common.dependencies import require_admin
from common.utils.pagination import paginated, pagination_params
from common.utils.serializers import model_to_dict, public_user
from database.models import AiRequest, File, Job, JobStatus, Organization, UsageEvent, User
from database.session import get_db

router = APIRouter(dependencies=[Depends(require_admin)])


@router.get("/users")
def list_users(db: Session = Depends(get_db), pagination: dict = Depends(pagination_params)) -> dict:
    total = db.scalar(select(func.count()).select_from(User))
    users = db.scalars(
        select(User).order_by(User.created_at.desc()).offset(pagination["offset"]).limit(pagination["limit"])
    ).all()
    return paginated([public_user(user) for user in users], total or 0, pagination["page"], pagination["page_size"])


@router.get("/organizations")
def list_organizations(db: Session = Depends(get_db), pagination: dict = Depends(pagination_params)) -> dict:
    total = db.scalar(select(func.count()).select_from(Organization))
    organizations = db.scalars(
        select(Organization).order_by(Organization.created_at.desc()).offset(pagination["offset"]).limit(pagination["limit"])
    ).all()
    return paginated([model_to_dict(org) for org in organizations], total or 0, pagination["page"], pagination["page_size"])


@router.get("/usage")
def usage(db: Session = Depends(get_db)) -> dict:
    usage_rows = db.execute(
        select(UsageEvent.event_type, func.sum(UsageEvent.quantity), func.count()).group_by(UsageEvent.event_type)
    ).all()
    ai = db.execute(
        select(
            func.coalesce(func.sum(AiRequest.input_tokens), 0),
            func.coalesce(func.sum(AiRequest.output_tokens), 0),
            func.coalesce(func.sum(AiRequest.cost_usd), 0),
            func.count(AiRequest.id),
        )
    ).one()
    files = db.execute(select(func.coalesce(func.sum(File.size_bytes), 0), func.count(File.id))).one()
    return {
        "usage": [{"eventType": row[0], "quantity": int(row[1] or 0), "count": row[2]} for row in usage_rows],
        "ai": {"inputTokens": int(ai[0]), "outputTokens": int(ai[1]), "costUsd": float(ai[2]), "count": ai[3]},
        "files": {"sizeBytes": int(files[0]), "count": files[1]},
    }


@router.get("/failed-jobs")
def failed_jobs(db: Session = Depends(get_db)) -> dict:
    jobs = db.scalars(select(Job).where(Job.status == JobStatus.FAILED).order_by(Job.updated_at.desc()).limit(100)).all()
    return {"items": [model_to_dict(job) for job in jobs]}


@router.get("/ai-costs")
def ai_costs(db: Session = Depends(get_db)) -> dict:
    rows = db.execute(
        select(
            AiRequest.organization_id,
            AiRequest.provider,
            AiRequest.model,
            func.sum(AiRequest.input_tokens),
            func.sum(AiRequest.output_tokens),
            func.sum(AiRequest.cost_usd),
            func.count(AiRequest.id),
        )
        .group_by(AiRequest.organization_id, AiRequest.provider, AiRequest.model)
        .order_by(func.count(AiRequest.id).desc())
        .limit(100)
    ).all()
    return {
        "items": [
            {
                "organizationId": row[0],
                "provider": row[1],
                "model": row[2],
                "inputTokens": int(row[3] or 0),
                "outputTokens": int(row[4] or 0),
                "costUsd": float(row[5] or 0),
                "count": row[6],
            }
            for row in rows
        ]
    }

