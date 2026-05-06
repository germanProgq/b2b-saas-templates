import { Router } from "express";
import Stripe from "stripe";
import { env } from "../config/env";
import { AppError } from "../common/errors/app-error";
import { asyncHandler } from "../common/errors/async-handler";
import { billingService } from "./billing.service";

export const stripeWebhookRoutes = Router();

stripeWebhookRoutes.post(
  "/",
  asyncHandler(async (req, res) => {
    if (!env.STRIPE_SECRET_KEY || !env.STRIPE_WEBHOOK_SECRET) {
      res.json({ received: true, configured: false });
      return;
    }

    const signature = req.header("stripe-signature");

    if (!signature) {
      throw new AppError(400, "missing_signature", "Stripe signature is required");
    }

    const stripe = new Stripe(env.STRIPE_SECRET_KEY);
    const event = stripe.webhooks.constructEvent(req.body, signature, env.STRIPE_WEBHOOK_SECRET);

    if (
      event.type === "customer.subscription.created" ||
      event.type === "customer.subscription.updated" ||
      event.type === "customer.subscription.deleted"
    ) {
      await billingService.syncStripeSubscription(event.data.object as Stripe.Subscription);
    }

    res.json({ received: true });
  })
);

