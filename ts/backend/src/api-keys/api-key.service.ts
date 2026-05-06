import { prisma } from "../database/client";
import { createSecret, sha256 } from "../common/utils/crypto";

type CreateApiKeyInput = {
  organizationId: string;
  name: string;
  scopes: string[];
  expiresAt?: Date;
};

export const apiKeyService = {
  create: async (input: CreateApiKeyInput) => {
    const key = createSecret("sk");
    const keyPrefix = key.slice(0, 12);

    const apiKey = await prisma.apiKey.create({
      data: {
        organizationId: input.organizationId,
        name: input.name,
        keyPrefix,
        keyHash: sha256(key),
        scopes: input.scopes,
        expiresAt: input.expiresAt
      }
    });

    return {
      apiKey,
      key
    };
  },

  revoke: async (id: string) =>
    prisma.apiKey.update({
      where: { id },
      data: { revokedAt: new Date() }
    })
};

