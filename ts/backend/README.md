# AI B2B SaaS Backend

Backend-only TypeScript template with the reusable shell most AI B2B SaaS apps need.

## Included Modules

- `auth`: login, signup, JWT sessions, password reset hooks, email verification hooks
- `users`: profile, status, preferences, last login
- `organizations`: B2B workspace/company model
- `members`: organization membership and invitations
- `roles`: owner, admin, member, viewer permissions
- `billing`: Stripe-ready subscription and webhook shell
- `usage`: tokens, API calls, files, workflows, storage
- `ai`: centralized `generateText`, `generateJson`, `embed`, and `transcribe`
- `prompts`: prompt records, versions, model settings, output schema, active version
- `files`: upload metadata, permissions, local storage driver, signed URL pattern
- `jobs`: long-running task records, retries, processing shell
- `api-keys`: customer programmatic access keys
- `webhooks`: inbound hooks and outbound customer deliveries
- `audit-logs`: tenant-scoped activity records
- `emails`: invite/reset/billing/report email records and SMTP sender
- `admin`: internal operational routes
- `config`, `database`, `common`: env, Prisma, middleware, guards, logging, validation

## Quick Start

```bash
cp .env.example .env
npm install
npm run prisma:generate
npm run db:push
npm run seed
npm run dev
```

The server listens on `http://localhost:4000` by default.

## Tenant Context

Tenant routes use `:organizationId` in the URL. Most organization-scoped endpoints run:

1. JWT auth
2. organization resolver
3. permission guard
4. input validator
5. usage/audit recording where relevant

## AI Wrapper

All provider calls go through `src/ai/ai.service.ts` and `src/ai/ai.providers.ts`.

Use these methods from product modules:

```ts
aiService.generateText(...)
aiService.generateJson(...)
aiService.embed(...)
aiService.transcribe(...)
```

Keep OpenAI, Anthropic, or other provider logic inside `src/ai`.

## Fill In Before Shipping

- Replace `JWT_SECRET` and `WEBHOOK_SIGNING_SECRET`.
- Configure Postgres in `DATABASE_URL`.
- Add Stripe keys and product price IDs.
- Switch `AI_PROVIDER` from `mock` to `openai` or `anthropic`.
- Replace local file storage with S3/R2 in `src/files/file-storage.service.ts` if needed.
- Add product-specific modules under `src/` and reuse the common guards/services.

