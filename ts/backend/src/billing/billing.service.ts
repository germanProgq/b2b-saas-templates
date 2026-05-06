import Stripe from "stripe";
import { env } from "../config/env";
import { prisma } from "../database/client";
import { AppError } from "../common/errors/app-error";

const stripe = env.STRIPE_SECRET_KEY ? new Stripe(env.STRIPE_SECRET_KEY) : undefined;

const ensureStripe = () => {
  if (!stripe) {
    throw new AppError(501, "stripe_not_configured", "Stripe is not configured");
  }

  return stripe;
};

export const billingService = {
  plans: async () => prisma.plan.findMany({ orderBy: { monthlyPriceUsd: "asc" } }),

  subscriptionForOrganization: async (organizationId: string) =>
    prisma.subscription.findFirst({
      where: { organizationId },
      include: { plan: true },
      orderBy: { createdAt: "desc" }
    }),

  createCheckoutSession: async (organizationId: string, planName: string) => {
    const client = ensureStripe();
    const [organization, plan] = await Promise.all([
      prisma.organization.findUniqueOrThrow({ where: { id: organizationId } }),
      prisma.plan.findUnique({ where: { name: planName } })
    ]);

    if (!plan?.stripePriceId) {
      throw new AppError(400, "plan_not_billable", "Plan is missing a Stripe price ID");
    }

    const session = await client.checkout.sessions.create({
      mode: "subscription",
      customer: organization.stripeCustomerId ?? undefined,
      line_items: [{ price: plan.stripePriceId, quantity: 1 }],
      success_url: `${env.APP_URL}/billing/success?session_id={CHECKOUT_SESSION_ID}`,
      cancel_url: `${env.APP_URL}/billing/canceled`,
      metadata: {
        organizationId,
        planId: plan.id
      }
    });

    return session;
  },

  createPortalSession: async (organizationId: string) => {
    const client = ensureStripe();
    const organization = await prisma.organization.findUniqueOrThrow({ where: { id: organizationId } });

    if (!organization.stripeCustomerId) {
      throw new AppError(400, "stripe_customer_missing", "Organization has no Stripe customer");
    }

    return client.billingPortal.sessions.create({
      customer: organization.stripeCustomerId,
      return_url: `${env.APP_URL}/billing`
    });
  },

  syncStripeSubscription: async (subscription: Stripe.Subscription) => {
    const rawSubscription = subscription as Stripe.Subscription & {
      current_period_start?: number;
      current_period_end?: number;
    };
    const organizationId = subscription.metadata.organizationId;
    const planId = subscription.metadata.planId;

    if (!organizationId) {
      return;
    }

    await prisma.subscription.upsert({
      where: { stripeSubscriptionId: subscription.id },
      update: {
        planId: planId || undefined,
        status: subscription.status.toUpperCase() as never,
        currentPeriodStart: rawSubscription.current_period_start
          ? new Date(rawSubscription.current_period_start * 1000)
          : undefined,
        currentPeriodEnd: rawSubscription.current_period_end
          ? new Date(rawSubscription.current_period_end * 1000)
          : undefined,
        cancelAtPeriodEnd: subscription.cancel_at_period_end
      },
      create: {
        organizationId,
        planId: planId || undefined,
        stripeSubscriptionId: subscription.id,
        status: subscription.status.toUpperCase() as never,
        currentPeriodStart: rawSubscription.current_period_start
          ? new Date(rawSubscription.current_period_start * 1000)
          : undefined,
        currentPeriodEnd: rawSubscription.current_period_end
          ? new Date(rawSubscription.current_period_end * 1000)
          : undefined,
        cancelAtPeriodEnd: subscription.cancel_at_period_end
      }
    });
  }
};
