import { Router } from "express";
import { z } from "zod";
import { asyncHandler } from "../common/errors/async-handler";
import { userAuthRequired } from "../common/middleware/auth";
import { validate } from "../common/validation/validate";
import { prisma } from "../database/client";

export const userRoutes = Router();

const updateProfileSchema = z.object({
  name: z.string().min(1).optional(),
  preferences: z.record(z.unknown()).optional()
});

userRoutes.use(userAuthRequired);

userRoutes.get(
  "/me",
  asyncHandler(async (req, res) => {
    const user = await prisma.user.findUniqueOrThrow({
      where: { id: req.user!.id },
      select: {
        id: true,
        email: true,
        name: true,
        status: true,
        preferences: true,
        lastLoginAt: true,
        emailVerifiedAt: true,
        memberships: {
          include: {
            organization: true,
            role: true
          }
        }
      }
    });

    res.json(user);
  })
);

userRoutes.patch(
  "/me",
  validate({ body: updateProfileSchema }),
  asyncHandler(async (req, res) => {
    const user = await prisma.user.update({
      where: { id: req.user!.id },
      data: req.body,
      select: {
        id: true,
        email: true,
        name: true,
        status: true,
        preferences: true,
        lastLoginAt: true,
        emailVerifiedAt: true
      }
    });

    res.json(user);
  })
);

