import { Router } from "express";
import { z } from "zod";
import { auditLogService } from "../audit-logs/audit-log.service";
import { AppError } from "../common/errors/app-error";
import { asyncHandler } from "../common/errors/async-handler";
import { userAuthRequired } from "../common/middleware/auth";
import { organizationResolver } from "../common/middleware/organization-resolver";
import { permissionGuard } from "../common/middleware/permission-guard";
import { slugify } from "../common/utils/slugify";
import { validate } from "../common/validation/validate";
import { prisma } from "../database/client";

export const organizationRoutes = Router();

const createOrganizationSchema = z.object({
  name: z.string().min(1),
  slug: z.string().min(1).optional()
});

const updateOrganizationSchema = z.object({
  name: z.string().min(1).optional(),
  metadata: z.record(z.unknown()).optional()
});

organizationRoutes.use(userAuthRequired);

organizationRoutes.get(
  "/",
  asyncHandler(async (req, res) => {
    const organizations = await prisma.organization.findMany({
      where: {
        members: {
          some: {
            userId: req.user!.id,
            status: "active"
          }
        }
      },
      include: {
        members: {
          where: { userId: req.user!.id },
          include: { role: true }
        }
      },
      orderBy: { createdAt: "asc" }
    });

    res.json({ items: organizations });
  })
);

organizationRoutes.post(
  "/",
  validate({ body: createOrganizationSchema }),
  asyncHandler(async (req, res) => {
    const ownerRole = await prisma.role.findUnique({ where: { name: "owner" } });

    if (!ownerRole) {
      throw new AppError(500, "roles_not_seeded", "Default roles are missing. Run npm run seed.");
    }

    const slug = req.body.slug ? slugify(req.body.slug) : slugify(req.body.name);
    const organization = await prisma.organization.create({
      data: {
        name: req.body.name,
        slug,
        members: {
          create: {
            userId: req.user!.id,
            roleId: ownerRole.id
          }
        }
      }
    });

    await auditLogService.record({
      organizationId: organization.id,
      userId: req.user!.id,
      action: "organization.create",
      entityType: "organization",
      entityId: organization.id
    });

    res.status(201).json(organization);
  })
);

organizationRoutes.get(
  "/:organizationId",
  organizationResolver,
  permissionGuard("organization:read"),
  asyncHandler(async (req, res) => {
    res.json(req.organization);
  })
);

organizationRoutes.patch(
  "/:organizationId",
  organizationResolver,
  permissionGuard("organization:write"),
  validate({ body: updateOrganizationSchema }),
  asyncHandler(async (req, res) => {
    const organization = await prisma.organization.update({
      where: { id: req.organization!.id },
      data: req.body
    });

    await auditLogService.record({
      organizationId: organization.id,
      userId: req.user!.id,
      action: "organization.update",
      entityType: "organization",
      entityId: organization.id
    });

    res.json(organization);
  })
);

