import { prisma } from "../database/client";

let started = false;

const processJob = async (jobId: string) => {
  const job = await prisma.job.update({
    where: { id: jobId },
    data: {
      status: "RUNNING",
      startedAt: new Date(),
      attempts: { increment: 1 }
    }
  });

  try {
    await prisma.job.update({
      where: { id: job.id },
      data: {
        status: "SUCCEEDED",
        result: {
          processed: true,
          type: job.type
        },
        finishedAt: new Date()
      }
    });
  } catch (error) {
    const attempts = job.attempts + 1;
    const shouldRetry = attempts < job.maxAttempts;

    await prisma.job.update({
      where: { id: job.id },
      data: {
        status: shouldRetry ? "QUEUED" : "FAILED",
        error: error instanceof Error ? error.message : "Unknown job error",
        runAt: shouldRetry ? new Date(Date.now() + 60_000) : job.runAt,
        finishedAt: shouldRetry ? null : new Date()
      }
    });
  }
};

const tick = async () => {
  const jobs = await prisma.job.findMany({
    where: {
      status: "QUEUED",
      runAt: { lte: new Date() }
    },
    orderBy: { createdAt: "asc" },
    take: 5
  });

  await Promise.all(jobs.map((job) => processJob(job.id)));
};

export const startJobWorker = () => {
  if (started || process.env.NODE_ENV === "test") {
    return;
  }

  started = true;
  const interval = setInterval(() => {
    tick().catch((error) => console.error("job_worker_error", error));
  }, 5_000);

  interval.unref();
};

