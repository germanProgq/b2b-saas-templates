# AI B2B SaaS Backend - Rust

Backend-only Rust template for AI B2B SaaS products. It mirrors the TypeScript backend shell in this repo with Axum, SQLx, Postgres, JWT auth, tenant/RBAC middleware, usage metering, prompt management, file/job/api-key/webhook/audit/email/admin modules, and one centralized AI wrapper.

Rust module folders use underscores where Rust requires valid identifiers: `api_keys` maps to the `api_keys` table, and `audit_logs` maps to the `audit_logs` table.

## Included Modules

- `auth`: signup, login, JWT sessions, password reset hooks, email verification hooks
- `users`: profile, status, preferences, last login
- `organizations`: B2B workspace/company model
- `members`: organization memberships and invitations
- `roles`: owner, admin, member, viewer permissions
- `billing`: Stripe-ready subscription and webhook shell
- `usage`: AI tokens, API calls, files, workflows, storage events
- `ai`: centralized `generate_text`, `generate_json`, `embed`, and `transcribe`
- `prompts`: prompt records, versions, model settings, active version, output schema
- `files`: metadata, permissions, storage driver, signed URL pattern
- `jobs`: long-running task records, retries, processing shell
- `api_keys`: customer programmatic access keys
- `webhooks`: inbound Stripe/customer hooks and outbound delivery records
- `audit_logs`: tenant-scoped B2B activity records
- `emails`: invite, reset, usage warning, billing failure, report email records
- `admin`: internal operational routes
- `config`, `database`, `common`: env, SQLx, middleware, guards, validation, errors, logging

## Quick Start

```bash
cp .env.example .env
cargo install sqlx-cli --no-default-features --features postgres
cargo sqlx database create
cargo sqlx migrate run
cargo run
```

The server listens on `http://localhost:4000` by default. `RUN_MIGRATIONS_ON_START=true` also runs migrations during local startup.

## Tenant Context

Tenant routes use `/v1/organizations/{organization_id}/...`. Organization-scoped endpoints run:

1. JWT auth middleware
2. organization resolver
3. permission guard
4. input validator
5. usage/audit recording where relevant

## Database Foundation

The first migration creates the reusable multi-tenant tables:

`users`, `organizations`, `organization_members`, `invitations`, `roles`, `permissions`, `role_permissions`, `subscriptions`, `plans`, `usage_events`, `ai_requests`, `prompts`, `prompt_versions`, `files`, `document_chunks`, `jobs`, `api_keys`, `webhooks`, `webhook_deliveries`, `audit_logs`, `emails`, and `idempotency_keys`.

Default roles, permissions, and starter/pro plans are seeded in the migration.

## Middleware

The common middleware includes JWT auth, organization resolution, permission guards, rate limiting, request logging through `TraceLayer`, error responses, request validation, usage metering services, and idempotency handling.

## AI Wrapper

All provider calls live in `src/ai/service.rs` and `src/ai/providers.rs`.

Use these methods from product modules:

```rust
ai_service.generate_text(input).await?;
ai_service.generate_json(input).await?;
ai_service.embed(input).await?;
ai_service.transcribe(input).await?;
```

Keep OpenAI, Anthropic, or other provider logic inside `src/ai`.

## Fill In Before Shipping

- Replace `JWT_SECRET`, `WEBHOOK_SIGNING_SECRET`, and Stripe secrets.
- Configure Postgres in `DATABASE_URL`.
- Switch `AI_PROVIDER` from `mock` to `openai` or `anthropic`.
- Set current provider model IDs in `.env`.
- Replace local file storage with S3/R2 in `src/files/storage.rs`.
- Add product-specific modules under `src/` and reuse the common guards/services.
