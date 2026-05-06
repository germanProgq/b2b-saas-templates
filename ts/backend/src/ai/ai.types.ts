export type AIContext = {
  organizationId: string;
  userId?: string;
};

export type AIUsage = {
  inputTokens: number;
  outputTokens: number;
  totalTokens: number;
  costUsd?: number;
};

export type GenerateTextInput = {
  context: AIContext;
  prompt: string;
  systemPrompt?: string;
  model?: string;
  temperature?: number;
  metadata?: Record<string, unknown>;
};

export type GenerateJsonInput = GenerateTextInput & {
  outputSchema?: Record<string, unknown>;
};

export type EmbedInput = {
  context: AIContext;
  text: string;
  model?: string;
  metadata?: Record<string, unknown>;
};

export type TranscribeInput = {
  context: AIContext;
  audio: Buffer;
  filename: string;
  mimeType: string;
  model?: string;
  metadata?: Record<string, unknown>;
};

export type TextResult = {
  text: string;
  provider: string;
  model: string;
  usage: AIUsage;
  latencyMs: number;
};

export type JsonResult = TextResult & {
  json: unknown;
};

export type EmbedResult = {
  embedding: number[];
  provider: string;
  model: string;
  usage: AIUsage;
  latencyMs: number;
};

export type TranscribeResult = {
  text: string;
  provider: string;
  model: string;
  usage: AIUsage;
  latencyMs: number;
};

export interface AIProvider {
  name: string;
  generateText(input: Omit<GenerateTextInput, "context">): Promise<Omit<TextResult, "latencyMs">>;
  embed(input: Omit<EmbedInput, "context">): Promise<Omit<EmbedResult, "latencyMs">>;
  transcribe(input: Omit<TranscribeInput, "context">): Promise<Omit<TranscribeResult, "latencyMs">>;
}

