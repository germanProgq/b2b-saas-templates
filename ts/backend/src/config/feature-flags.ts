export const featureFlags = {
  billingEnabled: Boolean(process.env.STRIPE_SECRET_KEY),
  outboundWebhooksEnabled: true,
  localUploadsEnabled: process.env.STORAGE_DRIVER !== "s3"
};

