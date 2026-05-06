import { Router } from "express";
import { asyncHandler } from "../common/errors/async-handler";
import { adminRequired } from "../common/middleware/admin-required";
import { getPagination, paginated } from "../common/utils/pagination";
import { prisma } from "../database/client";

export const adminRoutes = Router();

adminRoutes.use(...adminRequired);

adminRoutes.get(
  "/users",
  asyncHandler(async (req, res) => {
    const { skip, take, page, pageSize } = getPagination(req.query);
    const [items, total] = await Promise.all([
      prisma.user.findMany({
        select: {
          id: true,
          email: true,
          name: true,
          status: true,
          lastLoginAt: true,
          createdAt: true
        },
        orderBy: { createdAt: "desc" },
        skip,
        take
      }),
      prisma.user.count()
    ]);

    res.json(paginated(items, total, page, pageSize));
  })
);

adminRoutes.get(
  "/organizations",
  asyncHandler(async (req, res) => {
    const { skip, take, page, pageSize } = getPagination(req.query);
    const [items, total] = await Promise.all([
      prisma.organization.findMany({
        include: {
          _count: {
            select: {
              members: true,
              aiRequests: true,
              files: true,
              jobs: true
            }
          }
        },
        orderBy: { createdAt: "desc" },
        skip,
        take
      }),
      prisma.organization.count()
    ]);

    res.json(paginated(items, total, page, pageSize));
  })
);

adminRoutes.get(
  "/usage",
  asyncHandler(async (_req, res) => {
    const [usage, ai, files] = await Promise.all([
      prisma.usageEvent.groupBy({
        by: ["eventType"],
        _sum: { quantity: true },
        _count: true
      }),
      prisma.aiRequest.aggregate({
        _sum: {
          inputTokens: true,
          outputTokens: true,
          costUsd: true
        },
        _count: true
      }),
      prisma.file.aggregate({
        _sum: { sizeBytes: true },
        _count: true
      })
    ]);

    res.json({ usage, ai, files });
  })
);

adminRoutes.get(
  "/failed-jobs",
  asyncHandler(async (_req, res) => {
    const jobs = await prisma.job.findMany({
      where: { status: "FAILED" },
      orderBy: { updatedAt: "desc" },
      take: 100
    });

    res.json({ items: jobs });
  })
);

adminRoutes.get(
  "/ai-costs",
  asyncHandler(async (_req, res) => {
    const byOrganization = await prisma.aiRequest.groupBy({
      by: ["organizationId", "provider", "model"],
      _sum: {
        inputTokens: true,
        outputTokens: true,
        costUsd: true
      },
      _count: true,
      orderBy: {
        _count: {
          id: "desc"
        }
      },
      take: 100
    });

    res.json({ items: byOrganization });
  })
);

