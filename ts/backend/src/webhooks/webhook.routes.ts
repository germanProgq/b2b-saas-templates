import { Router } from "express";
import { z } from "zod";
import { auditLogService } from "../audit-logs/audit-log.service";
import { AppError } from "../common/errors/app-error";
import { asyncHandler } from "../common/errors/async-handler";
import { authRequired } from "../common/middleware/auth";
import { organizationResolver } from "../common/middleware/organization-resolver";
import { permissionGuard } from "../common/middleware/permission-guard";
import { createSecret, createTokenHash, timingSafeEqual } from "../common/utils/crypto";
import { getPagination, paginated } from "../common/utils/pagination";
import { validate } from "../common/validation/validate";
import { prisma } from "../database/client";
import { webhookService } from "./webhook.service";

export const webhookRoutes = Router({ mergeParams: true });

const publicWebhookSelect = {
  id: true,
  organizationId: true,
  url: true,
  events: true,
  isActive: true,
  createdAt: true,
  updatedAt: true
};

const createWebhookSchema = z.object({
  url: z.string().url(),
  events: z.array(z.string().min(1)).min(1)
});

const updateWebhookSchema = z.object({
  url: z.string().url().optional(),
  events: z.array(z.string().min(1)).min(1).optional(),
  isActive: z.boolean().optional()
});

const listQuerySchema = z.object({
  page: z.coerce.number().int().positive().optional(),
  pageSize: z.coerce.number().int().positive().max(100).optional()
});

webhookRoutes.post(
  "/inbound/:source",
  organizationResolver,
  asyncHandler(async (req, res) => {
    const signature = req.header("X-Webhook-Signature");
    const expected = webhookService.signatureForPayload(req.body);

    if (!signature || !timingSafeEqual(signature, expected)) {
      throw new AppError(401, "invalid_webhook_signature", "Webhook signature is invalid");
    }

    await auditLogService.record({
      organizationId: req.organization!.id,
      action: `webhook.inbound.${req.params.source}`,
      entityType: "webhook",
      metadata: { payload: req.body }
    });

    res.json({ received: true });
  })
);

webhookRoutes.use(authRequired, organizationResolver);

webhookRoutes.get(
  "/",
  permissionGuard("webhooks:read"),
  asyncHandler(async (req, res) => {
    const webhooks = await prisma.webhook.findMany({
      where: { organizationId: req.organization!.id },
      select: publicWebhookSelect,
      orderBy: { createdAt: "desc" }
    });

    res.json({ items: webhooks });
  })
);

webhookRoutes.post(
  "/",
  permissionGuard("webhooks:write"),
  validate({ body: createWebhookSchema }),
  asyncHandler(async (req, res) => {
    const secret = createSecret("whsec");
    const webhook = await prisma.webhook.create({
      data: {
        organizationId: req.organization!.id,
        url: req.body.url,
        events: req.body.events,
        secretHash: createTokenHash(secret),
        signingSecret: secret
      },
      select: publicWebhookSelect
    });

    await auditLogService.record({
      organizationId: req.organization!.id,
      userId: req.user?.id,
      action: "webhook.create",
      entityType: "webhook",
      entityId: webhook.id
    });

    res.status(201).json({ webhook, secret });
  })
);

webhookRoutes.patch(
  "/:webhookId",
  permissionGuard("webhooks:write"),
  validate({ body: updateWebhookSchema }),
  asyncHandler(async (req, res) => {
    const existing = await prisma.webhook.findFirst({
      where: {
        id: req.params.webhookId,
        organizationId: req.organization!.id
      }
    });

    if (!existing) {
      throw new AppError(404, "webhook_not_found", "Webhook not found");
    }

    const webhook = await prisma.webhook.update({
      where: { id: existing.id },
      data: req.body,
      select: publicWebhookSelect
    });

    res.json(webhook);
  })
);

webhookRoutes.post(
  "/:webhookId/test",
  permissionGuard("webhooks:write"),
  asyncHandler(async (req, res) => {
    const delivery = await webhookService.deliver({
      organizationId: req.organization!.id,
      webhookId: req.params.webhookId,
      eventType: "webhook.test",
      payload: {
        ok: true,
        organizationId: req.organization!.id
      }
    });

    res.status(201).json(delivery);
  })
);

webhookRoutes.get(
  "/deliveries",
  permissionGuard("webhooks:read"),
  validate({ query: listQuerySchema }),
  asyncHandler(async (req, res) => {
    const { skip, take, page, pageSize } = getPagination(req.query);
    const where = { organizationId: req.organization!.id };
    const [items, total] = await Promise.all([
      prisma.webhookDelivery.findMany({
        where,
        orderBy: { createdAt: "desc" },
        skip,
        take
      }),
      prisma.webhookDelivery.count({ where })
    ]);

    res.json(paginated(items, total, page, pageSize));
  })
);
