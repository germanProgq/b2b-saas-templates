import { Router } from "express";
import multer from "multer";
import { z } from "zod";
import { auditLogService } from "../audit-logs/audit-log.service";
import { AppError } from "../common/errors/app-error";
import { asyncHandler } from "../common/errors/async-handler";
import { authRequired } from "../common/middleware/auth";
import { organizationResolver } from "../common/middleware/organization-resolver";
import { permissionGuard } from "../common/middleware/permission-guard";
import { usageMeter } from "../common/middleware/usage-meter";
import { getPagination, paginated } from "../common/utils/pagination";
import { validate } from "../common/validation/validate";
import { prisma } from "../database/client";
import { storageDriver } from "./file-storage.service";

export const fileRoutes = Router({ mergeParams: true });

const upload = multer({ storage: multer.memoryStorage() });

const listQuerySchema = z.object({
  page: z.coerce.number().int().positive().optional(),
  pageSize: z.coerce.number().int().positive().max(100).optional()
});

fileRoutes.use(authRequired, organizationResolver);

fileRoutes.get(
  "/",
  permissionGuard("files:read"),
  validate({ query: listQuerySchema }),
  asyncHandler(async (req, res) => {
    const { skip, take, page, pageSize } = getPagination(req.query);
    const where = { organizationId: req.organization!.id };

    const [items, total] = await Promise.all([
      prisma.file.findMany({
        where,
        orderBy: { createdAt: "desc" },
        skip,
        take
      }),
      prisma.file.count({ where })
    ]);

    res.json(paginated(items, total, page, pageSize));
  })
);

fileRoutes.post(
  "/",
  permissionGuard("files:write"),
  upload.single("file"),
  asyncHandler(async (req, res) => {
    if (!req.file) {
      throw new AppError(400, "file_required", "Upload a file in the file field");
    }

    const stored = await storageDriver.put({
      organizationId: req.organization!.id,
      filename: req.file.originalname,
      buffer: req.file.buffer
    });

    const file = await prisma.file.create({
      data: {
        organizationId: req.organization!.id,
        uploadedById: req.user?.id,
        filename: req.file.originalname,
        mimeType: req.file.mimetype,
        sizeBytes: req.file.size,
        storageDriver: stored.storageDriver,
        storageKey: stored.storageKey,
        metadata: req.body.metadata ? JSON.parse(req.body.metadata) : undefined
      }
    });

    await Promise.all([
      usageMeter.record({
        organizationId: req.organization!.id,
        userId: req.user?.id,
        eventType: "files_uploaded",
        quantity: 1
      }),
      usageMeter.record({
        organizationId: req.organization!.id,
        userId: req.user?.id,
        eventType: "storage_bytes",
        quantity: req.file.size
      }),
      auditLogService.record({
        organizationId: req.organization!.id,
        userId: req.user?.id,
        action: "file.upload",
        entityType: "file",
        entityId: file.id
      })
    ]);

    res.status(201).json(file);
  })
);

fileRoutes.get(
  "/:fileId",
  permissionGuard("files:read"),
  asyncHandler(async (req, res) => {
    const file = await prisma.file.findFirst({
      where: {
        id: req.params.fileId,
        organizationId: req.organization!.id
      }
    });

    if (!file) {
      throw new AppError(404, "file_not_found", "File not found");
    }

    res.json(file);
  })
);

fileRoutes.get(
  "/:fileId/signed-url",
  permissionGuard("files:read"),
  asyncHandler(async (req, res) => {
    const file = await prisma.file.findFirst({
      where: {
        id: req.params.fileId,
        organizationId: req.organization!.id
      }
    });

    if (!file) {
      throw new AppError(404, "file_not_found", "File not found");
    }

    res.json({ url: await storageDriver.signedUrl(file) });
  })
);

fileRoutes.get(
  "/:fileId/download",
  permissionGuard("files:read"),
  asyncHandler(async (req, res) => {
    const file = await prisma.file.findFirst({
      where: {
        id: req.params.fileId,
        organizationId: req.organization!.id
      }
    });

    if (!file) {
      throw new AppError(404, "file_not_found", "File not found");
    }

    const localPath = storageDriver.localPath?.(file);

    if (!localPath) {
      throw new AppError(501, "download_not_supported", "Use signed URLs for this storage driver");
    }

    res.download(localPath, file.filename);
  })
);

