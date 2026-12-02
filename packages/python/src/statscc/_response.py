"""What a response says beyond its body: its request id, rate-limit and quota state, and `Retry-After`."""

from __future__ import annotations

import math
import time
from dataclasses import dataclass
from datetime import UTC, datetime
from email.utils import parsedate_to_datetime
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


def parse_retry_after(headers: httpx.Headers, now: float | None = None) -> float | None:
    """Seconds from `Retry-After`, sent as a number of seconds or as an HTTP date, never below zero.

    `now` is the Unix time an HTTP date is measured from, the current time when left out.
    """
    value = headers.get("retry-after", "").strip()
    if not value:
        return None
    try:
        seconds = float(value)
    except ValueError:
        pass
    else:
        return max(0.0, seconds) if math.isfinite(seconds) else None

    try:
        date = parsedate_to_datetime(value)
    except (TypeError, ValueError):
        return None

    # A date with a `-0000` zone parses without one, and HTTP dates are always UTC
    if date.tzinfo is None:
        date = date.replace(tzinfo=UTC)
    current = time.time() if now is None else now
    return max(0.0, date.timestamp() - current)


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
    """A finite number from a header, as an `int` when it is whole, or `None` when absent or malformed."""
    try:
        number = float(headers.get(name, ""))
    except ValueError:
        return None

    if not math.isfinite(number):
        return None
    return int(number) if number.is_integer() else number
