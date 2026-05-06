import { PrismaClient } from "@prisma/client";

const prisma = new PrismaClient();

const permissions = [
  "organization:read",
  "organization:write",
  "members:read",
  "members:write",
  "roles:read",
  "billing:read",
  "billing:write",
  "usage:read",
  "usage:write",
  "ai:run",
  "prompts:read",
  "prompts:write",
  "files:read",
  "files:write",
  "jobs:read",
  "jobs:write",
  "api_keys:read",
  "api_keys:write",
  "webhooks:read",
  "webhooks:write",
  "audit_logs:read",
  "emails:read",
  "emails:write"
];

const rolePermissions: Record<string, string[]> = {
  owner: permissions,
  admin: permissions.filter((permission) => permission !== "billing:write"),
  member: [
    "organization:read",
    "members:read",
    "usage:read",
    "ai:run",
    "prompts:read",
    "files:read",
    "files:write",
    "jobs:read",
    "jobs:write",
    "webhooks:read"
  ],
  viewer: [
    "organization:read",
    "members:read",
    "usage:read",
    "prompts:read",
    "files:read",
    "jobs:read",
    "webhooks:read",
    "audit_logs:read"
  ]
};

const plans = [
  {
    name: "starter",
    monthlyPriceUsd: "49.00",
    limits: {
      seats: 5,
      aiTokens: 1_000_000,
      storageGb: 10,
      apiCalls: 50_000
    }
  },
  {
    name: "pro",
    monthlyPriceUsd: "199.00",
    limits: {
      seats: 25,
      aiTokens: 10_000_000,
      storageGb: 100,
      apiCalls: 500_000
    }
  }
];

async function main() {
  for (const key of permissions) {
    await prisma.permission.upsert({
      where: { key },
      update: {},
      create: { key, description: key.replace(/[:_]/g, " ") }
    });
  }

  for (const [name, keys] of Object.entries(rolePermissions)) {
    const role = await prisma.role.upsert({
      where: { name },
      update: {},
      create: {
        name,
        description: `${name} role`
      }
    });

    const rolePermissionRows = await prisma.permission.findMany({
      where: { key: { in: keys } },
      select: { id: true }
    });

    for (const permission of rolePermissionRows) {
      await prisma.rolePermission.upsert({
        where: {
          roleId_permissionId: {
            roleId: role.id,
            permissionId: permission.id
          }
        },
        update: {},
        create: {
          roleId: role.id,
          permissionId: permission.id
        }
      });
    }
  }

  for (const plan of plans) {
    await prisma.plan.upsert({
      where: { name: plan.name },
      update: {
        monthlyPriceUsd: plan.monthlyPriceUsd,
        limits: plan.limits
      },
      create: plan
    });
  }
}

main()
  .then(async () => {
    await prisma.$disconnect();
  })
  .catch(async (error) => {
    console.error(error);
    await prisma.$disconnect();
    process.exit(1);
  });

