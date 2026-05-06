from __future__ import annotations

import io
from typing import Protocol

import anthropic
from openai import OpenAI

from ai.types import AIUsage, EmbedResult, TextResult, TranscribeResult
from common.errors.app_error import AppError
from config.env import settings


class AIProvider(Protocol):
    name: str

    def generate_text(
        self,
        prompt: str,
        system_prompt: str | None = None,
        model: str | None = None,
        temperature: float | None = None,
    ) -> TextResult:
        ...

    def embed(self, text: str, model: str | None = None) -> EmbedResult:
        ...

    def transcribe(self, audio: bytes, filename: str, mime_type: str, model: str | None = None) -> TranscribeResult:
        ...


def estimate_tokens(value: str) -> int:
    return int(len([word for word in value.split() if word]) * 1.3) + 1


class MockProvider:
    name = "mock"

    def generate_text(
        self,
        prompt: str,
        system_prompt: str | None = None,
        model: str | None = None,
        temperature: float | None = None,
    ) -> TextResult:
        if "Return only valid JSON" in prompt or "Return JSON that matches this schema" in prompt:
            text = '{"mock": true}'
        else:
            text = f"Mock AI response for: {prompt}"
        input_tokens = estimate_tokens(f"{system_prompt or ''} {prompt}")
        output_tokens = estimate_tokens(text)
        return TextResult(
            text=text,
            provider=self.name,
            model=model or settings.ai_text_model,
            usage=AIUsage(input_tokens, output_tokens, input_tokens + output_tokens, 0),
        )

    def embed(self, text: str, model: str | None = None) -> EmbedResult:
        chars = text or " "
        embedding = [round((ord(chars[index % len(chars)]) % 31) / 31, 6) for index in range(32)]
        input_tokens = estimate_tokens(text)
        return EmbedResult(
            embedding=embedding,
            provider=self.name,
            model=model or settings.ai_embedding_model,
            usage=AIUsage(input_tokens, 0, input_tokens, 0),
        )

    def transcribe(self, audio: bytes, filename: str, mime_type: str, model: str | None = None) -> TranscribeResult:
        return TranscribeResult(
            text=f"Mock transcript for {filename}",
            provider=self.name,
            model=model or settings.ai_transcribe_model,
            usage=AIUsage(),
        )


class OpenAIProvider:
    name = "openai"

    def __init__(self) -> None:
        if not settings.openai_api_key:
            raise AppError(500, "openai_not_configured", "OPENAI_API_KEY is required")
        self.client = OpenAI(api_key=settings.openai_api_key)

    def generate_text(
        self,
        prompt: str,
        system_prompt: str | None = None,
        model: str | None = None,
        temperature: float | None = None,
    ) -> TextResult:
        response = self.client.responses.create(
            model=model or settings.ai_text_model,
            instructions=system_prompt,
            input=prompt,
            temperature=temperature,
        )
        input_tokens = getattr(response.usage, "input_tokens", 0) if response.usage else 0
        output_tokens = getattr(response.usage, "output_tokens", 0) if response.usage else 0
        return TextResult(
            text=getattr(response, "output_text", "") or "",
            provider=self.name,
            model=getattr(response, "model", model or settings.ai_text_model),
            usage=AIUsage(input_tokens, output_tokens, input_tokens + output_tokens, 0),
        )

    def embed(self, text: str, model: str | None = None) -> EmbedResult:
        response = self.client.embeddings.create(model=model or settings.ai_embedding_model, input=text)
        input_tokens = getattr(response.usage, "prompt_tokens", 0) if response.usage else 0
        return EmbedResult(
            embedding=response.data[0].embedding if response.data else [],
            provider=self.name,
            model=model or settings.ai_embedding_model,
            usage=AIUsage(input_tokens, 0, input_tokens, 0),
        )

    def transcribe(self, audio: bytes, filename: str, mime_type: str, model: str | None = None) -> TranscribeResult:
        file_obj = io.BytesIO(audio)
        file_obj.name = filename
        response = self.client.audio.transcriptions.create(
            file=file_obj,
            model=model or settings.ai_transcribe_model,
        )
        return TranscribeResult(
            text=response.text,
            provider=self.name,
            model=model or settings.ai_transcribe_model,
            usage=AIUsage(),
        )


class AnthropicProvider:
    name = "anthropic"

    def __init__(self) -> None:
        if not settings.anthropic_api_key:
            raise AppError(500, "anthropic_not_configured", "ANTHROPIC_API_KEY is required")
        self.client = anthropic.Anthropic(api_key=settings.anthropic_api_key)

    def generate_text(
        self,
        prompt: str,
        system_prompt: str | None = None,
        model: str | None = None,
        temperature: float | None = None,
    ) -> TextResult:
        response = self.client.messages.create(
            model=model or settings.ai_text_model,
            max_tokens=2048,
            system=system_prompt,
            temperature=temperature,
            messages=[{"role": "user", "content": prompt}],
        )
        text = "\n".join(item.text for item in response.content if item.type == "text")
        return TextResult(
            text=text,
            provider=self.name,
            model=response.model,
            usage=AIUsage(
                response.usage.input_tokens,
                response.usage.output_tokens,
                response.usage.input_tokens + response.usage.output_tokens,
                0,
            ),
        )

    def embed(self, text: str, model: str | None = None) -> EmbedResult:
        raise AppError(501, "provider_unsupported", "Embeddings are not implemented for Anthropic")

    def transcribe(self, audio: bytes, filename: str, mime_type: str, model: str | None = None) -> TranscribeResult:
        raise AppError(501, "provider_unsupported", "Transcription is not implemented for Anthropic")


def create_ai_provider() -> AIProvider:
    if settings.ai_provider == "openai":
        return OpenAIProvider()
    if settings.ai_provider == "anthropic":
        return AnthropicProvider()
    return MockProvider()
