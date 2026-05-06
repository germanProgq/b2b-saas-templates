import { adminEmails } from "../../config/env";
import { AppError } from "../errors/app-error";
import { asyncHandler } from "../errors/async-handler";
import { userAuthRequired } from "./auth";

export const adminRequired = [
  userAuthRequired,
  asyncHandler(async (req, _res, next) => {
    if (!req.user || !adminEmails.includes(req.user.email.toLowerCase())) {
      throw new AppError(403, "admin_required", "Admin access required");
    }

    next();
  })
];

