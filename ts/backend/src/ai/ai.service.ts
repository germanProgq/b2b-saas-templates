import type { Prisma } from "@prisma/client";
import { prisma } from "../database/client";
import { AppError } from "../common/errors/app-error";
import { usageMeter } from "../common/middleware/usage-meter";
import { createAIProvider } from "./ai.providers";
import type {
  AIContext,
  AIUsage,
  EmbedInput,
  EmbedResult,
  GenerateJsonInput,
  GenerateTextInput,
  JsonResult,
  TextResult,
  TranscribeInput,
  TranscribeResult
} from "./ai.types";

const provider = createAIProvider();

const nowMs = () => Date.now();

const recordAiRequest = async (input: {
  context: AIContext;
  provider: string;
  model: string;
  usage: AIUsage;
  latencyMs: number;
  status: "SUCCEEDED" | "FAILED";
  error?: string;
  metadata?: Record<string, unknown>;
}) =>
  prisma.aiRequest.create({
    data: {
      organizationId: input.context.organizationId,
      userId: input.context.userId,
      provider: input.provider,
      model: input.model,
      inputTokens: input.usage.inputTokens,
      outputTokens: input.usage.outputTokens,
      costUsd: input.usage.costUsd ?? 0,
      latencyMs: input.latencyMs,
      status: input.status,
      error: input.error,
      metadata: input.metadata as Prisma.InputJsonValue | undefined
    }
  });

const meterTokens = async (context: AIContext, usage: AIUsage) => {
  if (usage.totalTokens <= 0) {
    return;
  }

  await usageMeter.record({
    organizationId: context.organizationId,
    userId: context.userId,
    eventType: "ai_tokens",
    quantity: usage.totalTokens
  });
};

export const aiService = {
  generateText: async (input: GenerateTextInput): Promise<TextResult> => {
    const startedAt = nowMs();

    try {
      const result = await provider.generateText(input);
      const latencyMs = nowMs() - startedAt;

      await recordAiRequest({
        context: input.context,
        provider: result.provider,
        model: result.model,
        usage: result.usage,
        latencyMs,
        status: "SUCCEEDED",
        metadata: input.metadata
      });
      await meterTokens(input.context, result.usage);

      return { ...result, latencyMs };
    } catch (error) {
      const latencyMs = nowMs() - startedAt;

      await recordAiRequest({
        context: input.context,
        provider: provider.name,
        model: input.model ?? "unknown",
        usage: { inputTokens: 0, outputTokens: 0, totalTokens: 0, costUsd: 0 },
        latencyMs,
        status: "FAILED",
        error: error instanceof Error ? error.message : "Unknown AI error",
        metadata: input.metadata
      });

      throw error;
    }
  },

  generateJson: async (input: GenerateJsonInput): Promise<JsonResult> => {
    const schemaInstruction = input.outputSchema
      ? `\nReturn JSON that matches this schema: ${JSON.stringify(input.outputSchema)}`
      : "\nReturn only valid JSON.";
    const textResult = await aiService.generateText({
      ...input,
      prompt: `${input.prompt}${schemaInstruction}`
    });

    try {
      return {
        ...textResult,
        json: JSON.parse(textResult.text)
      };
    } catch {
      throw new AppError(502, "invalid_ai_json", "AI response was not valid JSON", {
        text: textResult.text
      });
    }
  },

  embed: async (input: EmbedInput): Promise<EmbedResult> => {
    const startedAt = nowMs();

    try {
      const result = await provider.embed(input);
      const latencyMs = nowMs() - startedAt;

      await recordAiRequest({
        context: input.context,
        provider: result.provider,
        model: result.model,
        usage: result.usage,
        latencyMs,
        status: "SUCCEEDED",
        metadata: input.metadata
      });
      await meterTokens(input.context, result.usage);

      return { ...result, latencyMs };
    } catch (error) {
      const latencyMs = nowMs() - startedAt;

      await recordAiRequest({
        context: input.context,
        provider: provider.name,
        model: input.model ?? "unknown",
        usage: { inputTokens: 0, outputTokens: 0, totalTokens: 0, costUsd: 0 },
        latencyMs,
        status: "FAILED",
        error: error instanceof Error ? error.message : "Unknown AI error",
        metadata: input.metadata
      });

      throw error;
    }
  },

  transcribe: async (input: TranscribeInput): Promise<TranscribeResult> => {
    const startedAt = nowMs();

    try {
      const result = await provider.transcribe(input);
      const latencyMs = nowMs() - startedAt;

      await recordAiRequest({
        context: input.context,
        provider: result.provider,
        model: result.model,
        usage: result.usage,
        latencyMs,
        status: "SUCCEEDED",
        metadata: input.metadata
      });

      return { ...result, latencyMs };
    } catch (error) {
      const latencyMs = nowMs() - startedAt;

      await recordAiRequest({
        context: input.context,
        provider: provider.name,
        model: input.model ?? "unknown",
        usage: { inputTokens: 0, outputTokens: 0, totalTokens: 0, costUsd: 0 },
        latencyMs,
        status: "FAILED",
        error: error instanceof Error ? error.message : "Unknown AI error",
        metadata: input.metadata
      });

      throw error;
    }
  }
};
