import { Router } from "express";
import { z } from "zod";
import { auditLogService } from "../audit-logs/audit-log.service";
import { asyncHandler } from "../common/errors/async-handler";
import { userAuthRequired } from "../common/middleware/auth";
import { organizationResolver } from "../common/middleware/organization-resolver";
import { permissionGuard } from "../common/middleware/permission-guard";
import { validate } from "../common/validation/validate";
import { billingService } from "./billing.service";

export const billingRoutes = Router({ mergeParams: true });

const checkoutSchema = z.object({
  planName: z.string().min(1)
});

billingRoutes.use(userAuthRequired, organizationResolver);

billingRoutes.get(
  "/plans",
  permissionGuard("billing:read"),
  asyncHandler(async (_req, res) => {
    const plans = await billingService.plans();
    res.json({ items: plans });
  })
);

billingRoutes.get(
  "/subscription",
  permissionGuard("billing:read"),
  asyncHandler(async (req, res) => {
    const subscription = await billingService.subscriptionForOrganization(req.organization!.id);
    res.json({ subscription });
  })
);

billingRoutes.post(
  "/checkout-session",
  permissionGuard("billing:write"),
  validate({ body: checkoutSchema }),
  asyncHandler(async (req, res) => {
    const session = await billingService.createCheckoutSession(req.organization!.id, req.body.planName);

    await auditLogService.record({
      organizationId: req.organization!.id,
      userId: req.user!.id,
      action: "billing.checkout_session.create",
      entityType: "subscription"
    });

    res.status(201).json({ id: session.id, url: session.url });
  })
);

billingRoutes.post(
  "/portal-session",
  permissionGuard("billing:write"),
  asyncHandler(async (req, res) => {
    const session = await billingService.createPortalSession(req.organization!.id);
    res.status(201).json({ id: session.id, url: session.url });
  })
);

