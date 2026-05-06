import { Router } from "express";
import multer from "multer";
import { z } from "zod";
import { AppError } from "../common/errors/app-error";
import { asyncHandler } from "../common/errors/async-handler";
import { authRequired } from "../common/middleware/auth";
import { organizationResolver } from "../common/middleware/organization-resolver";
import { permissionGuard } from "../common/middleware/permission-guard";
import { validate } from "../common/validation/validate";
import { aiService } from "./ai.service";

export const aiRoutes = Router({ mergeParams: true });

const upload = multer({ storage: multer.memoryStorage() });

const generateTextSchema = z.object({
  prompt: z.string().min(1),
  systemPrompt: z.string().optional(),
  model: z.string().optional(),
  temperature: z.number().min(0).max(2).optional(),
  metadata: z.record(z.unknown()).optional()
});

const generateJsonSchema = generateTextSchema.extend({
  outputSchema: z.record(z.unknown()).optional()
});

const embedSchema = z.object({
  text: z.string().min(1),
  model: z.string().optional(),
  metadata: z.record(z.unknown()).optional()
});

aiRoutes.use(authRequired, organizationResolver, permissionGuard("ai:run"));

aiRoutes.post(
  "/generate-text",
  validate({ body: generateTextSchema }),
  asyncHandler(async (req, res) => {
    const result = await aiService.generateText({
      context: {
        organizationId: req.organization!.id,
        userId: req.user?.id
      },
      ...req.body
    });

    res.json(result);
  })
);

aiRoutes.post(
  "/generate-json",
  validate({ body: generateJsonSchema }),
  asyncHandler(async (req, res) => {
    const result = await aiService.generateJson({
      context: {
        organizationId: req.organization!.id,
        userId: req.user?.id
      },
      ...req.body
    });

    res.json(result);
  })
);

aiRoutes.post(
  "/embed",
  validate({ body: embedSchema }),
  asyncHandler(async (req, res) => {
    const result = await aiService.embed({
      context: {
        organizationId: req.organization!.id,
        userId: req.user?.id
      },
      ...req.body
    });

    res.json(result);
  })
);

aiRoutes.post(
  "/transcribe",
  upload.single("file"),
  asyncHandler(async (req, res) => {
    if (!req.file) {
      throw new AppError(400, "file_required", "Upload an audio file in the file field");
    }

    const result = await aiService.transcribe({
      context: {
        organizationId: req.organization!.id,
        userId: req.user?.id
      },
      audio: req.file.buffer,
      filename: req.file.originalname,
      mimeType: req.file.mimetype,
      model: typeof req.body.model === "string" ? req.body.model : undefined
    });

    res.json(result);
  })
);

