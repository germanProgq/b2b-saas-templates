from dataclasses import dataclass
from typing import Any


@dataclass
class AIContext:
    organization_id: str
    user_id: str | None = None


@dataclass
class AIUsage:
    input_tokens: int = 0
    output_tokens: int = 0
    total_tokens: int = 0
    cost_usd: float = 0


@dataclass
class TextResult:
    text: str
    provider: str
    model: str
    usage: AIUsage
    latency_ms: int = 0


@dataclass
class JsonResult(TextResult):
    json: Any = None


@dataclass
class EmbedResult:
    embedding: list[float]
    provider: str
    model: str
    usage: AIUsage
    latency_ms: int = 0


@dataclass
class TranscribeResult:
    text: str
    provider: str
    model: str
    usage: AIUsage
    latency_ms: int = 0

