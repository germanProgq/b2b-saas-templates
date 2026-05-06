import type { Prisma } from "@prisma/client";
import { prisma } from "../../database/client";

type UsageInput = {
  organizationId: string;
  userId?: string;
  eventType: string;
  quantity: number;
  metadata?: Record<string, unknown>;
};

export const usageMeter = {
  record: async (input: UsageInput) =>
    prisma.usageEvent.create({
      data: {
        organizationId: input.organizationId,
        userId: input.userId,
        eventType: input.eventType,
        quantity: input.quantity,
        metadata: input.metadata as Prisma.InputJsonValue | undefined
      }
    })
};
