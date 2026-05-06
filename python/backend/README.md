# AI B2B SaaS Backend

Backend-only Python/FastAPI template with the reusable shell most AI B2B SaaS apps need.

## Included Modules

- `auth`: login, signup, JWT sessions, password reset hooks, email verification hooks
- `users`: profile, status, preferences, last login
- `organizations`: B2B workspace/company model
- `members`: organization membership and invitations
- `roles`: owner, admin, member, viewer permissions
- `billing`: Stripe-ready subscription and webhook shell
- `usage`: tokens, API calls, files, workflows, storage
- `ai`: centralized `generate_text`, `generate_json`, `embed`, and `transcribe`
- `prompts`: prompt records, versions, model settings, output schema, active version
- `files`: upload metadata, permissions, local storage driver, signed URL pattern, document chunks
- `jobs`: long-running task records, retries, processing shell
- `api_keys`: customer programmatic access keys, exposed as `/api-keys`
- `webhooks`: inbound webhook capture, outbound customer webhooks, and delivery tracking
- `audit_logs`: tenant-scoped activity records, exposed as `/audit-logs`
- `emails`: invite/reset/billing/report email records and SMTP sender
- `admin`: internal operational routes
- `config`, `database`, `common`: env, SQLAlchemy, middleware, guards, logging, validation

## Quick Start

```bash
cd python/backend
cp .env.example .env
python -m venv .venv
source .venv/bin/activate
pip install -e ".[dev]"
python scripts/seed.py
uvicorn app:app --reload --port 8000 --app-dir src
```

The server listens on `http://localhost:8000` by default.

## Tenant Context

Tenant routes use `{organization_id}` in the URL. Most organization-scoped endpoints run:

1. JWT or API key authentication
2. organization resolver
3. permission guard
4. Pydantic input validation
5. usage/audit recording where relevant

## AI Wrapper

All provider calls go through `src/ai/service.py` and `src/ai/providers.py`.

Use this service from product modules:

```python
from ai.service import ai_service

ai_service.generate_text(...)
ai_service.generate_json(...)
ai_service.embed(...)
ai_service.transcribe(...)
```

Keep OpenAI, Anthropic, or other provider logic inside `src/ai`.

## Database

The template uses SQLAlchemy models for these tables:

`users`, `organizations`, `organization_members`, `invitations`, `roles`, `permissions`,
`subscriptions`, `plans`, `usage_events`, `ai_requests`, `prompts`, `prompt_versions`,
`files`, `document_chunks`, `jobs`, `api_keys`, `webhooks`, `webhook_deliveries`,
`audit_logs`, and `emails`.

SQLite is the default for local development. Use a Postgres URL for production:

```env
DATABASE_URL=postgresql+psycopg://postgres:postgres@localhost:5432/ai_saas_template
```

## Fill In Before Shipping

- Replace `JWT_SECRET` and `WEBHOOK_SIGNING_SECRET`.
- Configure Postgres in `DATABASE_URL`.
- Add Stripe keys and product price IDs.
- Switch `AI_PROVIDER` from `mock` to `openai` or `anthropic`.
- Replace local file storage with S3/R2 in `src/files/storage.py` if needed.
- Replace `jobs.service.run_job_once` with real product processing.
- Add product-specific modules under `src/` and reuse the common guards/services.
