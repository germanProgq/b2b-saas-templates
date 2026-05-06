import { createApp } from "./app";
import { env } from "./config/env";
import { startJobWorker } from "./jobs/job.processor";

const app = createApp();

const server = app.listen(env.PORT, () => {
  console.log(`API listening on ${env.APP_URL}`);
});

startJobWorker();

const shutdown = async () => {
  server.close(() => {
    process.exit(0);
  });
};

process.on("SIGTERM", shutdown);
process.on("SIGINT", shutdown);

