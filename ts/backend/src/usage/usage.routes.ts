import { Router } from "express";
import { z } from "zod";
import { asyncHandler } from "../common/errors/async-handler";
import { authRequired } from "../common/middleware/auth";
import { organizationResolver } from "../common/middleware/organization-resolver";
import { permissionGuard } from "../common/middleware/permission-guard";
import { usageMeter } from "../common/middleware/usage-meter";
import { validate } from "../common/validation/validate";
import { prisma } from "../database/client";

export const usageRoutes = Router({ mergeParams: true });

const usageEventSchema = z.object({
  eventType: z.string().min(1),
  quantity: z.number().int().positive(),
  metadata: z.record(z.unknown()).optional()
});

usageRoutes.use(authRequired, organizationResolver);

usageRoutes.get(
  "/summary",
  permissionGuard("usage:read"),
  asyncHandler(async (req, res) => {
    const [events, aiCost, storage] = await Promise.all([
      prisma.usageEvent.groupBy({
        by: ["eventType"],
        where: { organizationId: req.organization!.id },
        _sum: { quantity: true },
        _count: true
      }),
      prisma.aiRequest.aggregate({
        where: { organizationId: req.organization!.id },
        _sum: {
          inputTokens: true,
          outputTokens: true,
          costUsd: true
        },
        _count: true
      }),
      prisma.file.aggregate({
        where: { organizationId: req.organization!.id },
        _sum: { sizeBytes: true },
        _count: true
      })
    ]);

    res.json({
      events,
      ai: {
        requests: aiCost._count,
        inputTokens: aiCost._sum.inputTokens ?? 0,
        outputTokens: aiCost._sum.outputTokens ?? 0,
        costUsd: aiCost._sum.costUsd ?? 0
      },
      files: {
        count: storage._count,
        storageBytes: storage._sum.sizeBytes ?? 0
      }
    });
  })
);

usageRoutes.post(
  "/events",
  permissionGuard("usage:write"),
  validate({ body: usageEventSchema }),
  asyncHandler(async (req, res) => {
    const event = await usageMeter.record({
      organizationId: req.organization!.id,
      userId: req.user?.id,
      eventType: req.body.eventType,
      quantity: req.body.quantity,
      metadata: req.body.metadata
    });

    res.status(201).json(event);
  })
);

