import type { RequestHandler } from "express";

type CachedResponse = {
  statusCode: number;
  body: unknown;
  expiresAt: number;
};

const cache = new Map<string, CachedResponse>();
const ttlMs = 10 * 60 * 1000;

export const idempotencyHandler: RequestHandler = (req, res, next) => {
  const key = req.header("Idempotency-Key");

  if (!key || !["POST", "PATCH", "PUT"].includes(req.method)) {
    next();
    return;
  }

  req.idempotencyKey = key;
  const cacheKey = `${req.method}:${req.originalUrl}:${key}`;
  const cached = cache.get(cacheKey);

  if (cached && cached.expiresAt > Date.now()) {
    res.status(cached.statusCode).json(cached.body);
    return;
  }

  const originalJson = res.json.bind(res);

  res.json = (body: unknown) => {
    if (res.statusCode >= 200 && res.statusCode < 300) {
      cache.set(cacheKey, {
        statusCode: res.statusCode,
        body,
        expiresAt: Date.now() + ttlMs
      });
    }

    return originalJson(body);
  };

  next();
};

