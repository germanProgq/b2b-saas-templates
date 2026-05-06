import crypto from "crypto";

export const sha256 = (value: string) => crypto.createHash("sha256").update(value).digest("hex");

export const createSecret = (prefix: string) => `${prefix}_${crypto.randomBytes(32).toString("base64url")}`;

export const createTokenHash = (token: string) => sha256(token);

export const timingSafeEqual = (left: string, right: string) => {
  const leftBuffer = Buffer.from(left);
  const rightBuffer = Buffer.from(right);

  if (leftBuffer.length !== rightBuffer.length) {
    return false;
  }

  return crypto.timingSafeEqual(leftBuffer, rightBuffer);
};

