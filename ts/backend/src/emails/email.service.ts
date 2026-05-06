import type { Prisma } from "@prisma/client";
import nodemailer from "nodemailer";
import { env } from "../config/env";
import { prisma } from "../database/client";

type SendEmailInput = {
  organizationId?: string;
  userId?: string;
  to: string;
  subject: string;
  template: string;
  payload?: Record<string, unknown>;
};

const transporter = env.SMTP_HOST
  ? nodemailer.createTransport({
      host: env.SMTP_HOST,
      port: env.SMTP_PORT,
      secure: env.SMTP_PORT === 465,
      auth: env.SMTP_USER
        ? {
            user: env.SMTP_USER,
            pass: env.SMTP_PASS
          }
        : undefined
    })
  : undefined;

const renderText = (template: string, payload?: Record<string, unknown>) =>
  `${template}\n\n${JSON.stringify(payload ?? {}, null, 2)}`;

export const emailService = {
  send: async (input: SendEmailInput) => {
    const email = await prisma.email.create({
      data: {
        organizationId: input.organizationId,
        userId: input.userId,
        to: input.to,
        subject: input.subject,
        template: input.template,
        payload: input.payload as Prisma.InputJsonValue | undefined
      }
    });

    if (!transporter) {
      return {
        email,
        configured: false
      };
    }

    try {
      await transporter.sendMail({
        from: env.EMAIL_FROM,
        to: input.to,
        subject: input.subject,
        text: renderText(input.template, input.payload)
      });

      const sent = await prisma.email.update({
        where: { id: email.id },
        data: {
          status: "SENT",
          sentAt: new Date()
        }
      });

      return {
        email: sent,
        configured: true
      };
    } catch (error) {
      const failed = await prisma.email.update({
        where: { id: email.id },
        data: {
          status: "FAILED",
          error: error instanceof Error ? error.message : "Unknown email error"
        }
      });

      return {
        email: failed,
        configured: true
      };
    }
  }
};
