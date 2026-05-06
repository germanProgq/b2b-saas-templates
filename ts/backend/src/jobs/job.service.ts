import type { Prisma } from "@prisma/client";
import { prisma } from "../database/client";

type CreateJobInput = {
  organizationId: string;
  createdById?: string;
  type: string;
  payload: Record<string, unknown>;
  runAt?: Date;
  maxAttempts?: number;
};

export const jobService = {
  create: async (input: CreateJobInput) =>
    prisma.job.create({
      data: {
        organizationId: input.organizationId,
        createdById: input.createdById,
        type: input.type,
        payload: input.payload as Prisma.InputJsonValue,
        runAt: input.runAt,
        maxAttempts: input.maxAttempts
      }
    }),

  retry: async (jobId: string, organizationId: string) =>
    prisma.job.update({
      where: { id: jobId },
      data: {
        status: "QUEUED",
        error: null,
        runAt: new Date()
      }
    })
};
