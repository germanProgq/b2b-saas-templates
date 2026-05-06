import type { RequestHandler } from "express";
import { AppError } from "../errors/app-error";

export const permissionGuard =
  (permission: string): RequestHandler =>
  (req, _res, next) => {
    if (req.apiKey) {
      if (req.apiKey.scopes.includes("*") || req.apiKey.scopes.includes(permission)) {
        next();
        return;
      }

      throw new AppError(403, "missing_scope", `API key is missing scope: ${permission}`);
    }

    const permissions =
      req.membership?.role?.permissions?.map((rolePermission) => rolePermission.permission.key) ?? [];

    if (permissions.includes(permission)) {
      next();
      return;
    }

    throw new AppError(403, "missing_permission", `Missing permission: ${permission}`);
  };

