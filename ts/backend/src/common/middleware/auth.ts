import type { RequestHandler } from "express";
import jwt from "jsonwebtoken";
import { env } from "../../config/env";
import { prisma } from "../../database/client";
import { AppError } from "../errors/app-error";
import { asyncHandler } from "../errors/async-handler";
import { sha256 } from "../utils/crypto";

type JwtPayload = {
  sub: string;
  email: string;
};

const getBearerToken = (authorization?: string) => {
  if (!authorization?.startsWith("Bearer ")) {
    return undefined;
  }

  return authorization.slice("Bearer ".length).trim();
};

const authenticateJwt = async (token: string, req: Parameters<RequestHandler>[0]) => {
  const payload = jwt.verify(token, env.JWT_SECRET) as JwtPayload;
  const user = await prisma.user.findUnique({
    where: { id: payload.sub },
    select: {
      id: true,
      email: true,
      name: true,
      status: true
    }
  });

  if (!user || user.status !== "ACTIVE") {
    throw new AppError(401, "unauthorized", "Invalid session");
  }

  req.user = user;
};

const authenticateApiKey = async (token: string, req: Parameters<RequestHandler>[0]) => {
  const keyHash = sha256(token);
  const apiKey = await prisma.apiKey.findUnique({
    where: { keyHash },
    select: {
      id: true,
      organizationId: true,
      scopes: true,
      expiresAt: true,
      revokedAt: true
    }
  });

  if (!apiKey || apiKey.revokedAt || (apiKey.expiresAt && apiKey.expiresAt < new Date())) {
    throw new AppError(401, "unauthorized", "Invalid API key");
  }

  await prisma.apiKey.update({
    where: { id: apiKey.id },
    data: { lastUsedAt: new Date() }
  });

  req.apiKey = {
    id: apiKey.id,
    organizationId: apiKey.organizationId,
    scopes: apiKey.scopes
  };
};

const authenticateRequest = async (req: Parameters<RequestHandler>[0]) => {
  const token = getBearerToken(req.header("Authorization")) ?? req.header("X-API-Key");

  if (!token) {
    return;
  }

  if (token.startsWith("sk_")) {
    await authenticateApiKey(token, req);
  } else {
    await authenticateJwt(token, req);
  }
};

export const optionalAuth = asyncHandler(async (req, _res, next) => {
  await authenticateRequest(req);

  next();
});

export const authRequired = asyncHandler(async (req, res, next) => {
  await authenticateRequest(req);

  if (!req.user && !req.apiKey) {
    throw new AppError(401, "unauthorized", "Authentication required");
  }

  next();
});

export const userAuthRequired = asyncHandler(async (req, res, next) => {
  await authenticateRequest(req);

  if (!req.user) {
    throw new AppError(401, "unauthorized", "User session required");
  }

  next();
});
