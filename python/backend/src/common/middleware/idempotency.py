import hashlib
import json
from collections.abc import Awaitable, Callable
from typing import Any

from fastapi import Request, Response
from fastapi.responses import JSONResponse

_cache: dict[str, dict[str, Any]] = {}
_unsafe_methods = {"POST", "PATCH", "PUT", "DELETE"}


async def idempotency_middleware(
    request: Request, call_next: Callable[[Request], Awaitable[Response]]
) -> Response:
    key = request.headers.get("Idempotency-Key")
    if request.method not in _unsafe_methods or not key:
        return await call_next(request)

    body = await request.body()
    body_hash = hashlib.sha256(body).hexdigest()
    cache_key = f"{key}:{request.method}:{request.url.path}:{body_hash}"

    if cache_key in _cache:
        cached = _cache[cache_key]
        return JSONResponse(
            status_code=cached["status_code"],
            content=cached["content"],
            headers={"Idempotency-Status": "cached"},
        )

    response = await call_next(request)
    response_body = b""
    async for chunk in response.body_iterator:
        response_body += chunk

    headers = dict(response.headers)
    media_type = response.media_type
    if response.status_code < 500 and headers.get("content-type", "").startswith("application/json"):
        try:
            _cache[cache_key] = {
                "status_code": response.status_code,
                "content": json.loads(response_body.decode("utf-8")),
            }
        except json.JSONDecodeError:
            pass

    return Response(
        content=response_body,
        status_code=response.status_code,
        headers=headers,
        media_type=media_type,
    )

