import json
import time
from dataclasses import asdict
from typing import Any

from sqlalchemy.orm import Session

from ai.providers import create_ai_provider
from ai.types import AIContext, EmbedResult, JsonResult, TextResult, TranscribeResult
from common.errors.app_error import AppError
from common.middleware.usage_meter import record_usage
from database.models import AiRequest, AiRequestStatus


class AIService:
    def __init__(self) -> None:
        self.provider = create_ai_provider()

    def _record_request(
        self,
        db: Session,
        context: AIContext,
        provider: str,
        model: str,
        usage: Any,
        latency_ms: int,
        status: AiRequestStatus,
        error: str | None = None,
        metadata: dict | None = None,
    ) -> None:
        db.add(
            AiRequest(
                organization_id=context.organization_id,
                user_id=context.user_id,
                provider=provider,
                model=model,
                input_tokens=usage.input_tokens,
                output_tokens=usage.output_tokens,
                cost_usd=usage.cost_usd,
                latency_ms=latency_ms,
                status=status,
                error=error,
                metadata_=metadata,
            )
        )
        db.commit()

    def _meter_tokens(self, db: Session, context: AIContext, total_tokens: int) -> None:
        if total_tokens > 0:
            record_usage(db, context.organization_id, context.user_id, "ai_tokens", total_tokens)

    def generate_text(
        self,
        db: Session,
        context: AIContext,
        prompt: str,
        system_prompt: str | None = None,
        model: str | None = None,
        temperature: float | None = None,
        metadata: dict | None = None,
    ) -> TextResult:
        started_at = time.perf_counter()
        try:
            result = self.provider.generate_text(prompt, system_prompt, model, temperature)
            result.latency_ms = int((time.perf_counter() - started_at) * 1000)
            self._record_request(
                db, context, result.provider, result.model, result.usage, result.latency_ms, AiRequestStatus.SUCCEEDED, metadata=metadata
            )
            self._meter_tokens(db, context, result.usage.total_tokens)
            return result
        except Exception as exc:
            latency_ms = int((time.perf_counter() - started_at) * 1000)
            self._record_request(
                db,
                context,
                self.provider.name,
                model or "unknown",
                type("Usage", (), {"input_tokens": 0, "output_tokens": 0, "cost_usd": 0})(),
                latency_ms,
                AiRequestStatus.FAILED,
                error=str(exc),
                metadata=metadata,
            )
            raise

    def generate_json(
        self,
        db: Session,
        context: AIContext,
        prompt: str,
        output_schema: dict | None = None,
        system_prompt: str | None = None,
        model: str | None = None,
        temperature: float | None = None,
        metadata: dict | None = None,
    ) -> JsonResult:
        schema_instruction = (
            f"\nReturn JSON that matches this schema: {json.dumps(output_schema)}"
            if output_schema
            else "\nReturn only valid JSON."
        )
        text_result = self.generate_text(
            db,
            context,
            prompt=f"{prompt}{schema_instruction}",
            system_prompt=system_prompt,
            model=model,
            temperature=temperature,
            metadata=metadata,
        )
        try:
            parsed = json.loads(text_result.text)
        except json.JSONDecodeError as exc:
            raise AppError(502, "invalid_ai_json", "AI response was not valid JSON", {"text": text_result.text}) from exc
        return JsonResult(**asdict(text_result), json=parsed)

    def embed(
        self,
        db: Session,
        context: AIContext,
        text: str,
        model: str | None = None,
        metadata: dict | None = None,
    ) -> EmbedResult:
        started_at = time.perf_counter()
        try:
            result = self.provider.embed(text, model)
            result.latency_ms = int((time.perf_counter() - started_at) * 1000)
            self._record_request(
                db, context, result.provider, result.model, result.usage, result.latency_ms, AiRequestStatus.SUCCEEDED, metadata=metadata
            )
            self._meter_tokens(db, context, result.usage.total_tokens)
            return result
        except Exception as exc:
            latency_ms = int((time.perf_counter() - started_at) * 1000)
            self._record_request(
                db,
                context,
                self.provider.name,
                model or "unknown",
                type("Usage", (), {"input_tokens": 0, "output_tokens": 0, "cost_usd": 0})(),
                latency_ms,
                AiRequestStatus.FAILED,
                error=str(exc),
                metadata=metadata,
            )
            raise

    def transcribe(
        self,
        db: Session,
        context: AIContext,
        audio: bytes,
        filename: str,
        mime_type: str,
        model: str | None = None,
        metadata: dict | None = None,
    ) -> TranscribeResult:
        started_at = time.perf_counter()
        try:
            result = self.provider.transcribe(audio, filename, mime_type, model)
            result.latency_ms = int((time.perf_counter() - started_at) * 1000)
            self._record_request(
                db, context, result.provider, result.model, result.usage, result.latency_ms, AiRequestStatus.SUCCEEDED, metadata=metadata
            )
            return result
        except Exception as exc:
            latency_ms = int((time.perf_counter() - started_at) * 1000)
            self._record_request(
                db,
                context,
                self.provider.name,
                model or "unknown",
                type("Usage", (), {"input_tokens": 0, "output_tokens": 0, "cost_usd": 0})(),
                latency_ms,
                AiRequestStatus.FAILED,
                error=str(exc),
                metadata=metadata,
            )
            raise


ai_service = AIService()

