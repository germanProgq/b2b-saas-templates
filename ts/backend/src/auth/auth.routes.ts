import { Router } from "express";
import { z } from "zod";
import { asyncHandler } from "../common/errors/async-handler";
import { userAuthRequired } from "../common/middleware/auth";
import { validate } from "../common/validation/validate";
import { authService } from "./auth.service";

export const authRoutes = Router();

const signupSchema = z.object({
  email: z.string().email(),
  password: z.string().min(8),
  name: z.string().min(1).optional(),
  organizationName: z.string().min(1)
});

const loginSchema = z.object({
  email: z.string().email(),
  password: z.string().min(1)
});

const passwordResetRequestSchema = z.object({
  email: z.string().email()
});

const passwordResetConfirmSchema = z.object({
  token: z.string().min(1),
  password: z.string().min(8)
});

const emailVerificationSchema = z.object({
  token: z.string().min(1)
});

authRoutes.post(
  "/signup",
  validate({ body: signupSchema }),
  asyncHandler(async (req, res) => {
    const result = await authService.signup(req.body);
    res.status(201).json(result);
  })
);

authRoutes.post(
  "/login",
  validate({ body: loginSchema }),
  asyncHandler(async (req, res) => {
    const result = await authService.login(req.body);
    res.json(result);
  })
);

authRoutes.get(
  "/session",
  userAuthRequired,
  asyncHandler(async (req, res) => {
    const session = await authService.session(req.user!.id);
    res.json(session);
  })
);

authRoutes.post(
  "/password-reset/request",
  validate({ body: passwordResetRequestSchema }),
  asyncHandler(async (_req, res) => {
    res.json({ accepted: true });
  })
);

authRoutes.post(
  "/password-reset/confirm",
  validate({ body: passwordResetConfirmSchema }),
  asyncHandler(async (_req, res) => {
    res.json({ accepted: true });
  })
);

authRoutes.post(
  "/email-verification/confirm",
  validate({ body: emailVerificationSchema }),
  asyncHandler(async (_req, res) => {
    res.json({ accepted: true });
  })
);

