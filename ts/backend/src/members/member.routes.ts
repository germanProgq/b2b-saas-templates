import { Router } from "express";
import { z } from "zod";
import { auditLogService } from "../audit-logs/audit-log.service";
import { AppError } from "../common/errors/app-error";
import { asyncHandler } from "../common/errors/async-handler";
import { userAuthRequired } from "../common/middleware/auth";
import { organizationResolver } from "../common/middleware/organization-resolver";
import { permissionGuard } from "../common/middleware/permission-guard";
import { createSecret, createTokenHash } from "../common/utils/crypto";
import { validate } from "../common/validation/validate";
import { prisma } from "../database/client";

export const memberRoutes = Router({ mergeParams: true });

const inviteSchema = z.object({
  email: z.string().email(),
  role: z.enum(["admin", "member", "viewer"]).default("member")
});

const updateMemberSchema = z.object({
  role: z.enum(["owner", "admin", "member", "viewer"]).optional(),
  status: z.enum(["active", "disabled"]).optional()
});

memberRoutes.use(userAuthRequired, organizationResolver);

memberRoutes.get(
  "/",
  permissionGuard("members:read"),
  asyncHandler(async (req, res) => {
    const members = await prisma.organizationMember.findMany({
      where: { organizationId: req.organization!.id },
      include: {
        user: {
          select: {
            id: true,
            email: true,
            name: true,
            status: true,
            lastLoginAt: true
          }
        },
        role: true
      },
      orderBy: { createdAt: "asc" }
    });

    res.json({ items: members });
  })
);

memberRoutes.post(
  "/invitations",
  permissionGuard("members:write"),
  validate({ body: inviteSchema }),
  asyncHandler(async (req, res) => {
    const role = await prisma.role.findUnique({ where: { name: req.body.role } });

    if (!role) {
      throw new AppError(400, "invalid_role", "Role does not exist");
    }

    const token = createSecret("invite");
    const invitation = await prisma.invitation.create({
      data: {
        organizationId: req.organization!.id,
        email: req.body.email.toLowerCase(),
        roleId: role.id,
        tokenHash: createTokenHash(token),
        invitedById: req.user!.id,
        expiresAt: new Date(Date.now() + 7 * 24 * 60 * 60 * 1000)
      }
    });

    await auditLogService.record({
      organizationId: req.organization!.id,
      userId: req.user!.id,
      action: "member.invite",
      entityType: "invitation",
      entityId: invitation.id,
      metadata: { email: invitation.email, role: req.body.role }
    });

    res.status(201).json({
      invitation,
      inviteToken: token
    });
  })
);

memberRoutes.patch(
  "/:memberId",
  permissionGuard("members:write"),
  validate({ body: updateMemberSchema }),
  asyncHandler(async (req, res) => {
    const existingMember = await prisma.organizationMember.findUnique({
      where: { id: req.params.memberId }
    });

    if (!existingMember || existingMember.organizationId !== req.organization!.id) {
      throw new AppError(404, "member_not_found", "Member not found");
    }

    const role = req.body.role
      ? await prisma.role.findUnique({ where: { name: req.body.role } })
      : undefined;

    if (req.body.role && !role) {
      throw new AppError(400, "invalid_role", "Role does not exist");
    }

    const member = await prisma.organizationMember.update({
      where: { id: existingMember.id },
      data: {
        roleId: role?.id,
        status: req.body.status
      },
      include: {
        user: true,
        role: true
      }
    });

    await auditLogService.record({
      organizationId: req.organization!.id,
      userId: req.user!.id,
      action: "member.update",
      entityType: "organization_member",
      entityId: member.id
    });

    res.json(member);
  })
);

memberRoutes.delete(
  "/:memberId",
  permissionGuard("members:write"),
  asyncHandler(async (req, res) => {
    const member = await prisma.organizationMember.findUnique({
      where: { id: req.params.memberId }
    });

    if (!member || member.organizationId !== req.organization!.id) {
      throw new AppError(404, "member_not_found", "Member not found");
    }

    await prisma.organizationMember.delete({ where: { id: member.id } });

    await auditLogService.record({
      organizationId: req.organization!.id,
      userId: req.user!.id,
      action: "member.remove",
      entityType: "organization_member",
      entityId: member.id
    });

    res.status(204).send();
  })
);
