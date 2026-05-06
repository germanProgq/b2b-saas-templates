# TypeScript AI B2B SaaS Backend Template

This template contains a backend-only TypeScript shell for multi-tenant AI B2B SaaS products.

The backend lives in `backend/` and includes auth, users, organizations, RBAC, billing, usage metering, AI calls, prompt management, files, jobs, API keys, webhooks, audit logs, emails, admin routes, and a Prisma database schema.

## Start

```bash
cd backend
cp .env.example .env
npm install
npm run prisma:generate
npm run db:push
npm run seed
npm run dev
```

The default `AI_PROVIDER=mock` lets the API run before you add provider credentials.

