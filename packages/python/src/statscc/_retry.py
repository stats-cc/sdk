from __future__ import annotations

import math
import random
import time
from collections.abc import Callable
from email.utils import parsedate_to_datetime

import httpx

INITIAL_DELAY = 0.5
MAX_BACKOFF = 8.0


def is_retryable_status(status: int, kind: str | None) -> bool:
    """Whether a failed response is worth retrying: a 429 other than `quota_exceeded`, or any 5xx."""
    if status == 429:
        return kind != "quota_exceeded"
    return status >= 500


def retry_delay(attempt: int, headers: httpx.Headers | None, rand: Callable[[], float] | None = None) -> float:
    """Seconds to wait before retry number `attempt`, from 1.

    `Retry-After` when the response sent one, otherwise exponential backoff from 0.5 s to 8 s, jittered down by up to
    a quarter.
    """
    if headers is not None:
        retry_after = parse_retry_after(headers)
        if retry_after is not None:
            return retry_after
    backoff = min(INITIAL_DELAY * 2.0 ** (attempt - 1), MAX_BACKOFF)
    return backoff * (1 - (rand or random.random)() * 0.25)


def parse_retry_after(headers: httpx.Headers, now: float | None = None) -> float | None:
    """Seconds from `Retry-After`, sent as a number of seconds or as an HTTP date."""
    value = headers.get("retry-after")
    if value is None or value.strip() == "":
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
    current = time.time() if now is None else now
    return max(0.0, date.timestamp() - current)
