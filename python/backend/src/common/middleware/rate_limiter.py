import time
from collections import defaultdict, deque
from collections.abc import Awaitable, Callable

from fastapi import Request, Response
from fastapi.responses import JSONResponse

from config.env import settings

_hits: dict[str, deque[float]] = defaultdict(deque)


async def rate_limiter_middleware(
    request: Request, call_next: Callable[[Request], Awaitable[Response]]
) -> Response:
    window_seconds = settings.rate_limit_window_ms / 1000
    now = time.monotonic()
    client = request.client.host if request.client else "unknown"
    hits = _hits[client]

    while hits and hits[0] <= now - window_seconds:
        hits.popleft()

    if len(hits) >= settings.rate_limit_max:
        return JSONResponse(
            status_code=429,
            content={"error": {"code": "rate_limited", "message": "Too many requests", "details": {}}},
        )

    hits.append(now)
    return await call_next(request)

