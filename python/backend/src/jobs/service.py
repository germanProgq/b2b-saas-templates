from datetime import UTC, datetime

from sqlalchemy.orm import Session

from database.models import Job, JobStatus


def run_job_once(db: Session, job: Job) -> Job:
    job.status = JobStatus.RUNNING
    job.attempts += 1
    job.started_at = datetime.now(UTC)
    db.commit()

    try:
        job.result = {
            "message": "Job shell completed. Replace jobs.service.run_job_once with product logic.",
            "type": job.type,
        }
        job.status = JobStatus.SUCCEEDED
        job.error = None
    except Exception as exc:
        job.status = JobStatus.FAILED
        job.error = str(exc)
    finally:
        job.finished_at = datetime.now(UTC)
        db.commit()
        db.refresh(job)

    return job

