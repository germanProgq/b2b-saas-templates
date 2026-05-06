import type { Prisma } from "@prisma/client";
import { prisma } from "../database/client";

type AuditLogInput = {
  organizationId: string;
  userId?: string;
  action: string;
  entityType: string;
  entityId?: string;
  metadata?: Record<string, unknown>;
};

export const auditLogService = {
  record: async (input: AuditLogInput) =>
    prisma.auditLog.create({
      data: {
        organizationId: input.organizationId,
        userId: input.userId,
        action: input.action,
        entityType: input.entityType,
        entityId: input.entityId,
        metadata: input.metadata as Prisma.InputJsonValue | undefined
      }
    })
};
