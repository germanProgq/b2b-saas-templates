import { Router } from "express";
import { z } from "zod";
import { auditLogService } from "../audit-logs/audit-log.service";
import { AppError } from "../common/errors/app-error";
import { asyncHandler } from "../common/errors/async-handler";
import { authRequired } from "../common/middleware/auth";
import { organizationResolver } from "../common/middleware/organization-resolver";
import { permissionGuard } from "../common/middleware/permission-guard";
import { getPagination, paginated } from "../common/utils/pagination";
import { validate } from "../common/validation/validate";
import { prisma } from "../database/client";
import { jobService } from "./job.service";

export const jobRoutes = Router({ mergeParams: true });

const listQuerySchema = z.object({
  page: z.coerce.number().int().positive().optional(),
  pageSize: z.coerce.number().int().positive().max(100).optional(),
  status: z.enum(["QUEUED", "RUNNING", "SUCCEEDED", "FAILED", "CANCELED"]).optional()
});

const createJobSchema = z.object({
  type: z.string().min(1),
  payload: z.record(z.unknown()).default({}),
  runAt: z.coerce.date().optional(),
  maxAttempts: z.number().int().positive().max(10).optional()
});

jobRoutes.use(authRequired, organizationResolver);

jobRoutes.get(
  "/",
  permissionGuard("jobs:read"),
  validate({ query: listQuerySchema }),
  asyncHandler(async (req, res) => {
    const { skip, take, page, pageSize } = getPagination(req.query);
    const where = {
      organizationId: req.organization!.id,
      status: typeof req.query.status === "string" ? (req.query.status as never) : undefined
    };

    const [items, total] = await Promise.all([
      prisma.job.findMany({
        where,
        orderBy: { createdAt: "desc" },
        skip,
        take
      }),
      prisma.job.count({ where })
    ]);

    res.json(paginated(items, total, page, pageSize));
  })
);

jobRoutes.post(
  "/",
  permissionGuard("jobs:write"),
  validate({ body: createJobSchema }),
  asyncHandler(async (req, res) => {
    const job = await jobService.create({
      organizationId: req.organization!.id,
      createdById: req.user?.id,
      type: req.body.type,
      payload: req.body.payload,
      runAt: req.body.runAt,
      maxAttempts: req.body.maxAttempts
    });

    await auditLogService.record({
      organizationId: req.organization!.id,
      userId: req.user?.id,
      action: "job.create",
      entityType: "job",
      entityId: job.id
    });

    res.status(201).json(job);
  })
);

jobRoutes.post(
  "/:jobId/retry",
  permissionGuard("jobs:write"),
  asyncHandler(async (req, res) => {
    const existing = await prisma.job.findFirst({
      where: {
        id: req.params.jobId,
        organizationId: req.organization!.id
      }
    });

    if (!existing) {
      throw new AppError(404, "job_not_found", "Job not found");
    }

    const job = await jobService.retry(existing.id, req.organization!.id);
    res.json(job);
  })
);

