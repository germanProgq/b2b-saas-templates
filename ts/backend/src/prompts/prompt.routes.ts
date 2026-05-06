import { Router } from "express";
import { z } from "zod";
import { auditLogService } from "../audit-logs/audit-log.service";
import { AppError } from "../common/errors/app-error";
import { asyncHandler } from "../common/errors/async-handler";
import { authRequired } from "../common/middleware/auth";
import { organizationResolver } from "../common/middleware/organization-resolver";
import { permissionGuard } from "../common/middleware/permission-guard";
import { validate } from "../common/validation/validate";
import { prisma } from "../database/client";

export const promptRoutes = Router({ mergeParams: true });

const createPromptSchema = z.object({
  name: z.string().min(1),
  description: z.string().optional()
});

const createVersionSchema = z.object({
  name: z.string().min(1),
  model: z.string().min(1),
  systemPrompt: z.string().min(1),
  temperature: z.number().min(0).max(2).default(0.2),
  outputSchema: z.record(z.unknown()).optional(),
  isActive: z.boolean().default(false)
});

promptRoutes.use(authRequired, organizationResolver);

promptRoutes.get(
  "/",
  permissionGuard("prompts:read"),
  asyncHandler(async (req, res) => {
    const prompts = await prisma.prompt.findMany({
      where: { organizationId: req.organization!.id },
      include: {
        versions: {
          orderBy: { version: "desc" },
          take: 5
        }
      },
      orderBy: { createdAt: "desc" }
    });

    res.json({ items: prompts });
  })
);

promptRoutes.post(
  "/",
  permissionGuard("prompts:write"),
  validate({ body: createPromptSchema }),
  asyncHandler(async (req, res) => {
    const prompt = await prisma.prompt.create({
      data: {
        organizationId: req.organization!.id,
        name: req.body.name,
        description: req.body.description
      }
    });

    await auditLogService.record({
      organizationId: req.organization!.id,
      userId: req.user?.id,
      action: "prompt.create",
      entityType: "prompt",
      entityId: prompt.id
    });

    res.status(201).json(prompt);
  })
);

promptRoutes.get(
  "/:promptId/active",
  permissionGuard("prompts:read"),
  asyncHandler(async (req, res) => {
    const version = await prisma.promptVersion.findFirst({
      where: {
        organizationId: req.organization!.id,
        promptId: req.params.promptId,
        isActive: true
      }
    });

    if (!version) {
      throw new AppError(404, "active_prompt_not_found", "Active prompt version not found");
    }

    res.json(version);
  })
);

promptRoutes.post(
  "/:promptId/versions",
  permissionGuard("prompts:write"),
  validate({ body: createVersionSchema }),
  asyncHandler(async (req, res) => {
    const prompt = await prisma.prompt.findFirst({
      where: {
        id: req.params.promptId,
        organizationId: req.organization!.id
      }
    });

    if (!prompt) {
      throw new AppError(404, "prompt_not_found", "Prompt not found");
    }

    const latest = await prisma.promptVersion.findFirst({
      where: { promptId: prompt.id },
      orderBy: { version: "desc" }
    });

    const versionNumber = (latest?.version ?? 0) + 1;

    const version = await prisma.$transaction(async (tx) => {
      if (req.body.isActive) {
        await tx.promptVersion.updateMany({
          where: { promptId: prompt.id },
          data: { isActive: false }
        });
      }

      return tx.promptVersion.create({
        data: {
          organizationId: req.organization!.id,
          promptId: prompt.id,
          name: req.body.name,
          version: versionNumber,
          model: req.body.model,
          systemPrompt: req.body.systemPrompt,
          temperature: req.body.temperature,
          outputSchema: req.body.outputSchema,
          isActive: req.body.isActive
        }
      });
    });

    await auditLogService.record({
      organizationId: req.organization!.id,
      userId: req.user?.id,
      action: "prompt_version.create",
      entityType: "prompt_version",
      entityId: version.id
    });

    res.status(201).json(version);
  })
);

promptRoutes.patch(
  "/:promptId/versions/:versionId/activate",
  permissionGuard("prompts:write"),
  asyncHandler(async (req, res) => {
    const version = await prisma.promptVersion.findFirst({
      where: {
        id: req.params.versionId,
        promptId: req.params.promptId,
        organizationId: req.organization!.id
      }
    });

    if (!version) {
      throw new AppError(404, "prompt_version_not_found", "Prompt version not found");
    }

    const updated = await prisma.$transaction(async (tx) => {
      await tx.promptVersion.updateMany({
        where: { promptId: req.params.promptId },
        data: { isActive: false }
      });

      return tx.promptVersion.update({
        where: { id: version.id },
        data: { isActive: true }
      });
    });

    await auditLogService.record({
      organizationId: req.organization!.id,
      userId: req.user?.id,
      action: "prompt_version.activate",
      entityType: "prompt_version",
      entityId: updated.id
    });

    res.json(updated);
  })
);

