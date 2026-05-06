import { Router } from "express";
import { z } from "zod";
import { auditLogService } from "../audit-logs/audit-log.service";
import { AppError } from "../common/errors/app-error";
import { asyncHandler } from "../common/errors/async-handler";
import { userAuthRequired } from "../common/middleware/auth";
import { organizationResolver } from "../common/middleware/organization-resolver";
import { permissionGuard } from "../common/middleware/permission-guard";
import { validate } from "../common/validation/validate";
import { prisma } from "../database/client";
import { apiKeyService } from "./api-key.service";

export const apiKeyRoutes = Router({ mergeParams: true });

const createApiKeySchema = z.object({
  name: z.string().min(1),
  scopes: z.array(z.string().min(1)).default(["ai:run"]),
  expiresAt: z.coerce.date().optional()
});

apiKeyRoutes.use(userAuthRequired, organizationResolver);

apiKeyRoutes.get(
  "/",
  permissionGuard("api_keys:read"),
  asyncHandler(async (req, res) => {
    const keys = await prisma.apiKey.findMany({
      where: {
        organizationId: req.organization!.id
      },
      select: {
        id: true,
        name: true,
        keyPrefix: true,
        scopes: true,
        lastUsedAt: true,
        expiresAt: true,
        revokedAt: true,
        createdAt: true
      },
      orderBy: { createdAt: "desc" }
    });

    res.json({ items: keys });
  })
);

apiKeyRoutes.post(
  "/",
  permissionGuard("api_keys:write"),
  validate({ body: createApiKeySchema }),
  asyncHandler(async (req, res) => {
    const result = await apiKeyService.create({
      organizationId: req.organization!.id,
      name: req.body.name,
      scopes: req.body.scopes,
      expiresAt: req.body.expiresAt
    });

    await auditLogService.record({
      organizationId: req.organization!.id,
      userId: req.user!.id,
      action: "api_key.create",
      entityType: "api_key",
      entityId: result.apiKey.id
    });

    res.status(201).json(result);
  })
);

apiKeyRoutes.delete(
  "/:apiKeyId",
  permissionGuard("api_keys:write"),
  asyncHandler(async (req, res) => {
    const existing = await prisma.apiKey.findFirst({
      where: {
        id: req.params.apiKeyId,
        organizationId: req.organization!.id
      }
    });

    if (!existing) {
      throw new AppError(404, "api_key_not_found", "API key not found");
    }

    const apiKey = await apiKeyService.revoke(existing.id);

    await auditLogService.record({
      organizationId: req.organization!.id,
      userId: req.user!.id,
      action: "api_key.revoke",
      entityType: "api_key",
      entityId: apiKey.id
    });

    res.json(apiKey);
  })
);

