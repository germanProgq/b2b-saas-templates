import { Router } from "express";
import { asyncHandler } from "../common/errors/async-handler";
import { userAuthRequired } from "../common/middleware/auth";
import { prisma } from "../database/client";

export const roleRoutes = Router();

roleRoutes.use(userAuthRequired);

roleRoutes.get(
  "/",
  asyncHandler(async (_req, res) => {
    const roles = await prisma.role.findMany({
      include: {
        permissions: {
          include: {
            permission: true
          }
        }
      },
      orderBy: { name: "asc" }
    });

    res.json({ items: roles });
  })
);

