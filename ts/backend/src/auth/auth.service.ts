import bcrypt from "bcryptjs";
import jwt from "jsonwebtoken";
import { env } from "../config/env";
import { prisma } from "../database/client";
import { AppError } from "../common/errors/app-error";
import { slugify } from "../common/utils/slugify";

type SignupInput = {
  email: string;
  password: string;
  name?: string;
  organizationName: string;
};

type LoginInput = {
  email: string;
  password: string;
};

const publicUserSelect = {
  id: true,
  email: true,
  name: true,
  status: true,
  preferences: true,
  lastLoginAt: true,
  emailVerifiedAt: true,
  createdAt: true,
  updatedAt: true
};

const signToken = (user: { id: string; email: string }) =>
  jwt.sign({ email: user.email }, env.JWT_SECRET, {
    subject: user.id,
    expiresIn: env.JWT_EXPIRES_IN as jwt.SignOptions["expiresIn"]
  });

const uniqueOrganizationSlug = async (name: string) => {
  const base = slugify(name) || "organization";
  let slug = base;
  let suffix = 1;

  while (await prisma.organization.findUnique({ where: { slug }, select: { id: true } })) {
    suffix += 1;
    slug = `${base}-${suffix}`;
  }

  return slug;
};

export const authService = {
  signup: async (input: SignupInput) => {
    const email = input.email.toLowerCase();
    const existingUser = await prisma.user.findUnique({ where: { email }, select: { id: true } });

    if (existingUser) {
      throw new AppError(409, "email_in_use", "A user with this email already exists");
    }

    const ownerRole = await prisma.role.findUnique({ where: { name: "owner" } });

    if (!ownerRole) {
      throw new AppError(500, "roles_not_seeded", "Default roles are missing. Run npm run seed.");
    }

    const passwordHash = await bcrypt.hash(input.password, 12);
    const slug = await uniqueOrganizationSlug(input.organizationName);

    const result = await prisma.$transaction(async (tx) => {
      const user = await tx.user.create({
        data: {
          email,
          passwordHash,
          name: input.name
        },
        select: publicUserSelect
      });

      const organization = await tx.organization.create({
        data: {
          name: input.organizationName,
          slug
        }
      });

      await tx.organizationMember.create({
        data: {
          userId: user.id,
          organizationId: organization.id,
          roleId: ownerRole.id
        }
      });

      await tx.auditLog.create({
        data: {
          organizationId: organization.id,
          userId: user.id,
          action: "auth.signup",
          entityType: "organization",
          entityId: organization.id
        }
      });

      return { user, organization };
    });

    return {
      ...result,
      token: signToken(result.user)
    };
  },

  login: async (input: LoginInput) => {
    const user = await prisma.user.findUnique({
      where: { email: input.email.toLowerCase() }
    });

    if (!user?.passwordHash) {
      throw new AppError(401, "invalid_credentials", "Invalid email or password");
    }

    const valid = await bcrypt.compare(input.password, user.passwordHash);

    if (!valid || user.status !== "ACTIVE") {
      throw new AppError(401, "invalid_credentials", "Invalid email or password");
    }

    const updatedUser = await prisma.user.update({
      where: { id: user.id },
      data: { lastLoginAt: new Date() },
      select: publicUserSelect
    });

    return {
      user: updatedUser,
      token: signToken(updatedUser)
    };
  },

  session: async (userId: string) =>
    prisma.user.findUniqueOrThrow({
      where: { id: userId },
      select: {
        ...publicUserSelect,
        memberships: {
          include: {
            organization: true,
            role: true
          }
        }
      }
    })
};
