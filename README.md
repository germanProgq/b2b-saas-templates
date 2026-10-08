# b2b-saas-templates

Backend-only starter templates for B2B SaaS products, written three times over in Rust, Python, and TypeScript so you can pick the stack you want and start from the same shape. Each template ships the same reusable shell: authentication, organizations and memberships, roles and permissions, billing hooks, usage metering, file handling, background jobs, API keys, webhooks, audit logs, and one centralized AI wrapper.

All three use PostgreSQL and organization-scoped (multi-tenant) routing.

## Templates

| Stack | Framework | Data layer | Folder |
|-------|-----------|------------|--------|
| Rust | Axum | SQLx | `rust/backend` |
| Python | FastAPI | SQLAlchemy | `python/backend` |
| TypeScript | Express | Prisma | `ts/backend` |

## Shared modules

Each backend is organized by feature, not by type. The modules line up across all three stacks:

- `auth`: signup, login, JWT sessions, password reset and email verification hooks
- `users`: profile, status, preferences, last login
- `organizations` and `members`: the B2B workspace model and invitations
- `roles`: owner, admin, member, viewer permissions
- `billing`: Stripe-ready subscription and webhook shell
- `usage`: tokens, API calls, files, workflows, storage events
- `ai`: centralized text generation, JSON generation, embeddings, and transcription
- `prompts`: prompt records, versions, model settings, active version
- `files`: upload metadata, permissions, storage driver, signed URL pattern
- `jobs`: long-running task records, retries, processing shell
- `api_keys`: customer programmatic access keys
- `webhooks`: inbound hooks and outbound customer deliveries
- `audit_logs`: tenant-scoped activity records
- `emails`: invite, reset, billing, and report email records
- `admin`: internal operational routes
- `config`, `database`, `common`: env, middleware, guards, validation, logging

Organization-scoped routes run the same chain: authentication, organization resolver, permission guard, input validation, then usage and audit recording where relevant.

## Rust (`rust/backend`)

```bash
cd rust/backend
cp .env.example .env
cargo install sqlx-cli --no-default-features --features postgres
cargo sqlx database create
cargo sqlx migrate run
cargo run
```

Listens on `http://localhost:4000` by default.

## Python (`python/backend`)

```bash
cd python/backend
cp .env.example .env
python -m venv .venv
source .venv/bin/activate
pip install -e ".[dev]"
python scripts/seed.py
uvicorn app:app --reload --port 8000 --app-dir src
```

Listens on `http://localhost:8000` by default. Requires Python 3.11+.

## TypeScript (`ts/backend`)

```bash
cd ts/backend
cp .env.example .env
npm install
npm run prisma:generate
npm run db:push
npm run seed
npm run dev
```

Listens on `http://localhost:4000` by default. Requires Node 20+.

## Notes

These are starting points, not finished products. The billing, email, and AI provider pieces are wired as shells and hooks that expect your own keys and configuration through environment variables. Set your secrets in `.env`, never commit them. Each template has its own README under its folder with more detail.
