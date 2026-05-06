import fs from "fs/promises";
import path from "path";
import type { File as DbFile } from "@prisma/client";
import { env } from "../config/env";
import { AppError } from "../common/errors/app-error";
import { createSecret } from "../common/utils/crypto";

type StoreInput = {
  organizationId: string;
  filename: string;
  buffer: Buffer;
};

type StoredFile = {
  storageDriver: string;
  storageKey: string;
};

interface StorageDriver {
  put(input: StoreInput): Promise<StoredFile>;
  signedUrl(file: DbFile): Promise<string>;
  localPath?(file: DbFile): string;
}

class LocalStorageDriver implements StorageDriver {
  private root = path.resolve(env.LOCAL_UPLOAD_DIR);

  async put(input: StoreInput) {
    const safeName = input.filename.replace(/[^a-zA-Z0-9._-]/g, "_");
    const key = path.join(input.organizationId, `${createSecret("file")}-${safeName}`);
    const absolutePath = path.join(this.root, key);

    await fs.mkdir(path.dirname(absolutePath), { recursive: true });
    await fs.writeFile(absolutePath, input.buffer);

    return {
      storageDriver: "local",
      storageKey: key
    };
  }

  async signedUrl(file: DbFile) {
    return `/v1/organizations/${file.organizationId}/files/${file.id}/download`;
  }

  localPath(file: DbFile) {
    return path.join(this.root, file.storageKey);
  }
}

class S3StorageDriver implements StorageDriver {
  async put(): Promise<StoredFile> {
    throw new AppError(501, "s3_not_implemented", "Add an S3/R2 SDK implementation here");
  }

  async signedUrl(): Promise<string> {
    throw new AppError(501, "s3_not_implemented", "Add an S3/R2 signed URL implementation here");
  }
}

export const storageDriver: StorageDriver =
  env.STORAGE_DRIVER === "s3" ? new S3StorageDriver() : new LocalStorageDriver();

