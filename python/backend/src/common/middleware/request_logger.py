import time
from collections.abc import Awaitable, Callable

from fastapi import Request, Response

from common.logging import logger


async def request_logger_middleware(
    request: Request, call_next: Callable[[Request], Awaitable[Response]]
) -> Response:
    started_at = time.perf_counter()
    response = await call_next(request)
    latency_ms = int((time.perf_counter() - started_at) * 1000)
    logger.info(
        "request method=%s path=%s status=%s latency_ms=%s",
        request.method,
        request.url.path,
        response.status_code,
        latency_ms,
    )
    return response

