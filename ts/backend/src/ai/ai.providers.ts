import Anthropic from "@anthropic-ai/sdk";
import OpenAI from "openai";
import { toFile } from "openai/uploads";
import { env } from "../config/env";
import { AppError } from "../common/errors/app-error";
import type {
  AIProvider,
  EmbedInput,
  EmbedResult,
  GenerateTextInput,
  TranscribeInput,
  TranscribeResult
} from "./ai.types";

const estimateTokens = (value: string) => Math.ceil(value.split(/\s+/).filter(Boolean).length * 1.3);

class MockProvider implements AIProvider {
  name = "mock";

  async generateText(input: Omit<GenerateTextInput, "context">) {
    const text = `Mock AI response for: ${input.prompt}`;
    const inputTokens = estimateTokens(`${input.systemPrompt ?? ""} ${input.prompt}`);
    const outputTokens = estimateTokens(text);

    return {
      text,
      provider: this.name,
      model: input.model ?? env.AI_TEXT_MODEL,
      usage: {
        inputTokens,
        outputTokens,
        totalTokens: inputTokens + outputTokens,
        costUsd: 0
      }
    };
  }

  async embed(input: Omit<EmbedInput, "context">) {
    const values = Array.from({ length: 32 }, (_, index) => {
      const charCode = input.text.charCodeAt(index % Math.max(input.text.length, 1)) || 0;
      return Number(((charCode % 31) / 31).toFixed(6));
    });

    return {
      embedding: values,
      provider: this.name,
      model: input.model ?? env.AI_EMBEDDING_MODEL,
      usage: {
        inputTokens: estimateTokens(input.text),
        outputTokens: 0,
        totalTokens: estimateTokens(input.text),
        costUsd: 0
      }
    };
  }

  async transcribe(input: Omit<TranscribeInput, "context">) {
    return {
      text: `Mock transcript for ${input.filename}`,
      provider: this.name,
      model: input.model ?? env.AI_TRANSCRIBE_MODEL,
      usage: {
        inputTokens: 0,
        outputTokens: 0,
        totalTokens: 0,
        costUsd: 0
      }
    };
  }
}

class OpenAIProvider implements AIProvider {
  name = "openai";
  private client: OpenAI;

  constructor() {
    if (!env.OPENAI_API_KEY) {
      throw new AppError(500, "openai_not_configured", "OPENAI_API_KEY is required");
    }

    this.client = new OpenAI({ apiKey: env.OPENAI_API_KEY });
  }

  async generateText(input: Omit<GenerateTextInput, "context">) {
    const response = await (this.client.responses.create as any)({
      model: input.model ?? env.AI_TEXT_MODEL,
      instructions: input.systemPrompt,
      input: input.prompt,
      temperature: input.temperature
    });

    const text =
      response.output_text ??
      response.output?.flatMap((item: any) => item.content ?? []).find((content: any) => content.text)?.text ??
      "";

    const inputTokens = response.usage?.input_tokens ?? 0;
    const outputTokens = response.usage?.output_tokens ?? 0;

    return {
      text,
      provider: this.name,
      model: response.model ?? input.model ?? env.AI_TEXT_MODEL,
      usage: {
        inputTokens,
        outputTokens,
        totalTokens: inputTokens + outputTokens,
        costUsd: 0
      }
    };
  }

  async embed(input: Omit<EmbedInput, "context">) {
    const response = await this.client.embeddings.create({
      model: input.model ?? env.AI_EMBEDDING_MODEL,
      input: input.text
    });

    const inputTokens = response.usage?.prompt_tokens ?? 0;

    return {
      embedding: response.data[0]?.embedding ?? [],
      provider: this.name,
      model: input.model ?? env.AI_EMBEDDING_MODEL,
      usage: {
        inputTokens,
        outputTokens: 0,
        totalTokens: inputTokens,
        costUsd: 0
      }
    };
  }

  async transcribe(input: Omit<TranscribeInput, "context">) {
    const file = await toFile(input.audio, input.filename, { type: input.mimeType });
    const response = await this.client.audio.transcriptions.create({
      file,
      model: input.model ?? env.AI_TRANSCRIBE_MODEL
    });

    return {
      text: response.text,
      provider: this.name,
      model: input.model ?? env.AI_TRANSCRIBE_MODEL,
      usage: {
        inputTokens: 0,
        outputTokens: 0,
        totalTokens: 0,
        costUsd: 0
      }
    };
  }
}

class AnthropicProvider implements AIProvider {
  name = "anthropic";
  private client: Anthropic;

  constructor() {
    if (!env.ANTHROPIC_API_KEY) {
      throw new AppError(500, "anthropic_not_configured", "ANTHROPIC_API_KEY is required");
    }

    this.client = new Anthropic({ apiKey: env.ANTHROPIC_API_KEY });
  }

  async generateText(input: Omit<GenerateTextInput, "context">) {
    const response = await this.client.messages.create({
      model: input.model ?? env.AI_TEXT_MODEL,
      max_tokens: 2048,
      system: input.systemPrompt,
      temperature: input.temperature,
      messages: [{ role: "user", content: input.prompt }]
    });

    const text = response.content
      .filter((content) => content.type === "text")
      .map((content) => content.text)
      .join("\n");

    return {
      text,
      provider: this.name,
      model: response.model,
      usage: {
        inputTokens: response.usage.input_tokens,
        outputTokens: response.usage.output_tokens,
        totalTokens: response.usage.input_tokens + response.usage.output_tokens,
        costUsd: 0
      }
    };
  }

  async embed(_input: Omit<EmbedInput, "context">): Promise<Omit<EmbedResult, "latencyMs">> {
    throw new AppError(501, "provider_unsupported", "Embeddings are not implemented for Anthropic");
  }

  async transcribe(
    _input: Omit<TranscribeInput, "context">
  ): Promise<Omit<TranscribeResult, "latencyMs">> {
    throw new AppError(501, "provider_unsupported", "Transcription is not implemented for Anthropic");
  }
}

export const createAIProvider = (): AIProvider => {
  if (env.AI_PROVIDER === "openai") {
    return new OpenAIProvider();
  }

  if (env.AI_PROVIDER === "anthropic") {
    return new AnthropicProvider();
  }

  return new MockProvider();
};
