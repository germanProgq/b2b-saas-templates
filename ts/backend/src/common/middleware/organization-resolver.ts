import { prisma } from "../../database/client";
import { AppError } from "../errors/app-error";
import { asyncHandler } from "../errors/async-handler";

export const organizationResolver = asyncHandler(async (req, _res, next) => {
  const organizationId = req.params.organizationId ?? req.header("X-Organization-Id");

  if (!organizationId) {
    throw new AppError(400, "organization_required", "Organization context is required");
  }

  if (req.apiKey && req.apiKey.organizationId !== organizationId) {
    throw new AppError(403, "forbidden", "API key is not valid for this organization");
  }

  const organization = await prisma.organization.findUnique({
    where: { id: organizationId }
  });

  if (!organization) {
    throw new AppError(404, "organization_not_found", "Organization not found");
  }

  req.organization = organization;

  if (req.user) {
    const membership = await prisma.organizationMember.findUnique({
      where: {
        userId_organizationId: {
          userId: req.user.id,
          organizationId
        }
      },
      include: {
        role: {
          select: {
            name: true,
            permissions: {
              include: {
                permission: true
              }
            }
          }
        }
      }
    });

    if (!membership || membership.status !== "active") {
      throw new AppError(403, "not_member", "User is not a member of this organization");
    }

    req.membership = membership;
  }

  next();
});

