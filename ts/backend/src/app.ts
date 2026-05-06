import cors from "cors";
import express from "express";
import helmet from "helmet";
import { authRoutes } from "./auth/auth.routes";
import { userRoutes } from "./users/user.routes";
import { organizationRoutes } from "./organizations/organization.routes";
import { memberRoutes } from "./members/member.routes";
import { roleRoutes } from "./roles/role.routes";
import { billingRoutes } from "./billing/billing.routes";
import { stripeWebhookRoutes } from "./billing/stripe-webhook.routes";
import { usageRoutes } from "./usage/usage.routes";
import { aiRoutes } from "./ai/ai.routes";
import { promptRoutes } from "./prompts/prompt.routes";
import { fileRoutes } from "./files/file.routes";
import { jobRoutes } from "./jobs/job.routes";
import { apiKeyRoutes } from "./api-keys/api-key.routes";
import { webhookRoutes } from "./webhooks/webhook.routes";
import { auditLogRoutes } from "./audit-logs/audit-log.routes";
import { emailRoutes } from "./emails/email.routes";
import { adminRoutes } from "./admin/admin.routes";
import { errorHandler, notFoundHandler } from "./common/middleware/error-handler";
import { idempotencyHandler } from "./common/middleware/idempotency";
import { rateLimiter } from "./common/middleware/rate-limiter";
import { requestLogger } from "./common/middleware/request-logger";

export const createApp = () => {
  const app = express();

  app.use(helmet());
  app.use(cors());
  app.use(rateLimiter);
  app.use(requestLogger);

  app.use("/v1/billing/webhook", express.raw({ type: "application/json" }), stripeWebhookRoutes);

  app.use(express.json({ limit: "10mb" }));
  app.use(express.urlencoded({ extended: true }));
  app.use(idempotencyHandler);

  app.get("/health", (_req, res) => {
    res.json({ ok: true });
  });

  app.use("/v1/auth", authRoutes);
  app.use("/v1/users", userRoutes);
  app.use("/v1/organizations", organizationRoutes);
  app.use("/v1/organizations/:organizationId/members", memberRoutes);
  app.use("/v1/roles", roleRoutes);
  app.use("/v1/organizations/:organizationId/billing", billingRoutes);
  app.use("/v1/organizations/:organizationId/usage", usageRoutes);
  app.use("/v1/organizations/:organizationId/ai", aiRoutes);
  app.use("/v1/organizations/:organizationId/prompts", promptRoutes);
  app.use("/v1/organizations/:organizationId/files", fileRoutes);
  app.use("/v1/organizations/:organizationId/jobs", jobRoutes);
  app.use("/v1/organizations/:organizationId/api-keys", apiKeyRoutes);
  app.use("/v1/organizations/:organizationId/webhooks", webhookRoutes);
  app.use("/v1/organizations/:organizationId/audit-logs", auditLogRoutes);
  app.use("/v1/organizations/:organizationId/emails", emailRoutes);
  app.use("/v1/admin", adminRoutes);

  app.use(notFoundHandler);
  app.use(errorHandler);

  return app;
};

