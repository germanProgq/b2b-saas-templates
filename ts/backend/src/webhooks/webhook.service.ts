import crypto from "crypto";
import type { Prisma } from "@prisma/client";
import { env } from "../config/env";
import { prisma } from "../database/client";

const signPayload = (payload: string, secret: string) =>
  crypto.createHmac("sha256", secret).update(payload).digest("hex");

export const webhookService = {
  signatureForPayload: (payload: unknown) => signPayload(JSON.stringify(payload), env.WEBHOOK_SIGNING_SECRET),

  deliver: async (input: {
    organizationId: string;
    webhookId: string;
    eventType: string;
    payload: Record<string, unknown>;
  }) => {
    const webhook = await prisma.webhook.findFirstOrThrow({
      where: {
        id: input.webhookId,
        organizationId: input.organizationId,
        isActive: true
      },
      select: {
        id: true,
        organizationId: true,
        url: true,
        signingSecret: true,
        events: true,
        isActive: true,
        createdAt: true,
        updatedAt: true
      }
    });

    const delivery = await prisma.webhookDelivery.create({
      data: {
        organizationId: input.organizationId,
        webhookId: webhook.id,
        eventType: input.eventType,
        payload: input.payload as Prisma.InputJsonValue
      }
    });

    const body = JSON.stringify({
      id: delivery.id,
      eventType: input.eventType,
      payload: input.payload,
      createdAt: delivery.createdAt
    });

    try {
      const response = await fetch(webhook.url, {
        method: "POST",
        headers: {
          "content-type": "application/json",
          "x-webhook-id": webhook.id,
          "x-webhook-signature": signPayload(body, webhook.signingSecret)
        },
        body
      });

      return prisma.webhookDelivery.update({
        where: { id: delivery.id },
        data: {
          status: response.ok ? "SUCCEEDED" : "FAILED",
          responseStatus: response.status,
          responseBody: (await response.text()).slice(0, 10_000),
          attempts: { increment: 1 }
        }
      });
    } catch (error) {
      return prisma.webhookDelivery.update({
        where: { id: delivery.id },
        data: {
          status: "FAILED",
          responseBody: error instanceof Error ? error.message : "Unknown webhook error",
          attempts: { increment: 1 },
          nextAttemptAt: new Date(Date.now() + 60_000)
        }
      });
    }
  }
};
