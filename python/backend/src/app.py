from contextlib import asynccontextmanager

from fastapi import FastAPI
from fastapi.middleware.cors import CORSMiddleware

from admin.routes import router as admin_router
from ai.routes import router as ai_router
from api_keys.routes import router as api_key_router
from audit_logs.routes import router as audit_log_router
from auth.routes import router as auth_router
from billing.routes import router as billing_router
from billing.stripe_webhook_routes import router as stripe_webhook_router
from common.errors.handlers import register_error_handlers
from common.logging import configure_logging
from common.middleware.idempotency import idempotency_middleware
from common.middleware.rate_limiter import rate_limiter_middleware
from common.middleware.request_logger import request_logger_middleware
from config.env import settings
from database.models import Base
from database.seed import seed_defaults
from database.session import SessionLocal, engine
from emails.routes import router as email_router
from files.routes import router as file_router
from jobs.routes import router as job_router
from members.routes import router as member_router
from organizations.routes import router as organization_router
from prompts.routes import router as prompt_router
from roles.routes import router as role_router
from usage.routes import router as usage_router
from users.routes import router as user_router
from webhooks.routes import router as webhook_router


@asynccontextmanager
async def lifespan(_app: FastAPI):
    configure_logging()
    if settings.auto_create_tables:
        Base.metadata.create_all(bind=engine)
    if settings.auto_seed_defaults:
        db = SessionLocal()
        try:
            seed_defaults(db)
        finally:
            db.close()
    yield


def create_app() -> FastAPI:
    app = FastAPI(title="AI B2B SaaS Backend", version="0.1.0", lifespan=lifespan)

    app.add_middleware(
        CORSMiddleware,
        allow_origins=["*"],
        allow_credentials=True,
        allow_methods=["*"],
        allow_headers=["*"],
    )
    app.middleware("http")(rate_limiter_middleware)
    app.middleware("http")(request_logger_middleware)
    app.middleware("http")(idempotency_middleware)

    register_error_handlers(app)

    @app.get("/health")
    def health() -> dict:
        return {"ok": True}

    app.include_router(stripe_webhook_router, prefix="/v1/billing/webhook", tags=["billing"])
    app.include_router(auth_router, prefix="/v1/auth", tags=["auth"])
    app.include_router(user_router, prefix="/v1/users", tags=["users"])
    app.include_router(organization_router, prefix="/v1/organizations", tags=["organizations"])
    app.include_router(role_router, prefix="/v1/roles", tags=["roles"])
    app.include_router(member_router, prefix="/v1/organizations/{organization_id}/members", tags=["members"])
    app.include_router(billing_router, prefix="/v1/organizations/{organization_id}/billing", tags=["billing"])
    app.include_router(usage_router, prefix="/v1/organizations/{organization_id}/usage", tags=["usage"])
    app.include_router(ai_router, prefix="/v1/organizations/{organization_id}/ai", tags=["ai"])
    app.include_router(prompt_router, prefix="/v1/organizations/{organization_id}/prompts", tags=["prompts"])
    app.include_router(file_router, prefix="/v1/organizations/{organization_id}/files", tags=["files"])
    app.include_router(job_router, prefix="/v1/organizations/{organization_id}/jobs", tags=["jobs"])
    app.include_router(api_key_router, prefix="/v1/organizations/{organization_id}/api-keys", tags=["api-keys"])
    app.include_router(webhook_router, prefix="/v1/organizations/{organization_id}/webhooks", tags=["webhooks"])
    app.include_router(audit_log_router, prefix="/v1/organizations/{organization_id}/audit-logs", tags=["audit-logs"])
    app.include_router(email_router, prefix="/v1/organizations/{organization_id}/emails", tags=["emails"])
    app.include_router(admin_router, prefix="/v1/admin", tags=["admin"])

    return app


app = create_app()

