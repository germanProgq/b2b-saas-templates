import { Router } from "express";
import { z } from "zod";
import { auditLogService } from "../audit-logs/audit-log.service";
import { asyncHandler } from "../common/errors/async-handler";
import { userAuthRequired } from "../common/middleware/auth";
import { organizationResolver } from "../common/middleware/organization-resolver";
import { permissionGuard } from "../common/middleware/permission-guard";
import { getPagination, paginated } from "../common/utils/pagination";
import { validate } from "../common/validation/validate";
import { prisma } from "../database/client";
import { emailService } from "./email.service";

export const emailRoutes = Router({ mergeParams: true });

const listQuerySchema = z.object({
  page: z.coerce.number().int().positive().optional(),
  pageSize: z.coerce.number().int().positive().max(100).optional()
});

const sendEmailSchema = z.object({
  to: z.string().email(),
  subject: z.string().min(1),
  template: z.enum([
    "invite",
    "password_reset",
    "usage_warning",
    "billing_failure",
    "report",
    "custom"
  ]),
  payload: z.record(z.unknown()).optional()
});

emailRoutes.use(userAuthRequired, organizationResolver);

emailRoutes.get(
  "/",
  permissionGuard("emails:read"),
  validate({ query: listQuerySchema }),
  asyncHandler(async (req, res) => {
    const { skip, take, page, pageSize } = getPagination(req.query);
    const where = { organizationId: req.organization!.id };

    const [items, total] = await Promise.all([
      prisma.email.findMany({
        where,
        orderBy: { createdAt: "desc" },
        skip,
        take
      }),
      prisma.email.count({ where })
    ]);

    res.json(paginated(items, total, page, pageSize));
  })
);

emailRoutes.post(
  "/send",
  permissionGuard("emails:write"),
  validate({ body: sendEmailSchema }),
  asyncHandler(async (req, res) => {
    const result = await emailService.send({
      organizationId: req.organization!.id,
      userId: req.user!.id,
      to: req.body.to,
      subject: req.body.subject,
      template: req.body.template,
      payload: req.body.payload
    });

    await auditLogService.record({
      organizationId: req.organization!.id,
      userId: req.user!.id,
      action: "email.send",
      entityType: "email",
      entityId: result.email.id
    });

    res.status(201).json(result);
  })
);

