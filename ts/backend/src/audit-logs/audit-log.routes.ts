import { Router } from "express";
import { z } from "zod";
import { authRequired } from "../common/middleware/auth";
import { organizationResolver } from "../common/middleware/organization-resolver";
import { permissionGuard } from "../common/middleware/permission-guard";
import { validate } from "../common/validation/validate";
import { asyncHandler } from "../common/errors/async-handler";
import { prisma } from "../database/client";
import { getPagination, paginated } from "../common/utils/pagination";

export const auditLogRoutes = Router({ mergeParams: true });

const listQuerySchema = z.object({
  page: z.coerce.number().int().positive().optional(),
  pageSize: z.coerce.number().int().positive().max(100).optional(),
  action: z.string().optional(),
  entityType: z.string().optional()
});

auditLogRoutes.use(authRequired, organizationResolver);

auditLogRoutes.get(
  "/",
  permissionGuard("audit_logs:read"),
  validate({ query: listQuerySchema }),
  asyncHandler(async (req, res) => {
    const { skip, take, page, pageSize } = getPagination(req.query);
    const where = {
      organizationId: req.organization!.id,
      action: typeof req.query.action === "string" ? req.query.action : undefined,
      entityType: typeof req.query.entityType === "string" ? req.query.entityType : undefined
    };

    const [items, total] = await Promise.all([
      prisma.auditLog.findMany({
        where,
        orderBy: { createdAt: "desc" },
        skip,
        take
      }),
      prisma.auditLog.count({ where })
    ]);

    res.json(paginated(items, total, page, pageSize));
  })
);

