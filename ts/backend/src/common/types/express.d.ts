import type { Organization, OrganizationMember, User } from "@prisma/client";

declare global {
  namespace Express {
    interface Request {
      user?: Pick<User, "id" | "email" | "name" | "status">;
      organization?: Organization;
      membership?: OrganizationMember & {
        role?: {
          name: string;
          permissions?: Array<{ permission: { key: string } }>;
        };
      };
      apiKey?: {
        id: string;
        organizationId: string;
        scopes: string[];
      };
      idempotencyKey?: string;
    }
  }
}

export {};

