import type { Router } from "express";
import { authRequired } from "../middleware/auth";
import { organizationResolver } from "../middleware/organization-resolver";

export const applyTenantRouteGuards = (router: Router) => {
  router.use(authRequired, organizationResolver);
  return router;
};

