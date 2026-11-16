from __future__ import annotations

import math
from dataclasses import dataclass
from datetime import UTC, datetime
from typing import Generic, TypeVar

import httpx

from .types.ids import RequestId

T = TypeVar("T")


@dataclass(frozen=True)
class RateLimit:
    """The application's rate bucket, from the `RateLimit-*` headers."""

    limit: float
    """Requests a full bucket holds."""
    remaining: float
    """Requests left in the bucket."""
    reset: float
    """Seconds until the bucket is full again."""


@dataclass(frozen=True)
class Quota:
    """The quota window closest to running out, from the `x-quota-*` headers."""

    limit: float
    """Requests the window allows."""
    remaining: float
    """Requests left in the window."""
    reset_at: datetime
    """When the window resets, in UTC."""


@dataclass(frozen=True)
class ResponseMeta:
    """What a response said beyond its body."""

    status: int
    """HTTP status."""
    headers: httpx.Headers
    """Response headers."""
    request_id: RequestId | None
    """The `x-request-id` the API assigned, for support requests."""
    rate_limit: RateLimit | None
    """Rate-limit state, sent to requests made with an API key."""
    quota: Quota | None
    """Quota state, sent to requests made with an API key."""

    @classmethod
    def from_response(cls, response: httpx.Response) -> ResponseMeta:
        """Read the request id, rate-limit and quota state from a response's headers."""
        headers = response.headers
        return cls(
            status=response.status_code,
            headers=headers,
            request_id=headers.get("x-request-id"),
            rate_limit=_read_rate_limit(headers),
            quota=_read_quota(headers),
        )


@dataclass(frozen=True)
class APIResponse(Generic[T]):
    """A response body together with what the response said about it."""

    data: T
    """The parsed body."""
    response: ResponseMeta
    """Status, headers, request id, rate-limit and quota state."""


def _read_rate_limit(headers: httpx.Headers) -> RateLimit | None:
    limit = _read_number(headers, "ratelimit-limit")
    remaining = _read_number(headers, "ratelimit-remaining")
    reset = _read_number(headers, "ratelimit-reset")
    if limit is None or remaining is None or reset is None:
        return None
    return RateLimit(limit=limit, remaining=remaining, reset=reset)


def _read_quota(headers: httpx.Headers) -> Quota | None:
    limit = _read_number(headers, "x-quota-limit")
    remaining = _read_number(headers, "x-quota-remaining")
    reset = _read_number(headers, "x-quota-reset")
    if limit is None or remaining is None or reset is None:
        return None
    return Quota(limit=limit, remaining=remaining, reset_at=datetime.fromtimestamp(reset, UTC))


def _read_number(headers: httpx.Headers, name: str) -> float | None:
    value = headers.get(name)
    if value is None or value.strip() == "":
        return None
    try:
        number = float(value)
    except ValueError:
        return None
    if not math.isfinite(number):
        return None
    return int(number) if number.is_integer() else number
