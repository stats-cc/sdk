"""Which failed attempts are retried, and how long to wait before the next one."""

from __future__ import annotations

import random
from collections.abc import Callable

from ._exceptions import APIConnectionError, APIError
from ._response import parse_retry_after

_INITIAL_BACKOFF = 0.5
_MAX_BACKOFF = 8.0


def retry_wait(
    error: APIError | APIConnectionError,
    attempt: int,
    *,
    max_retries: int,
    max_retry_delay: float,
) -> float | None:
    """Seconds to wait before retrying the attempt that failed with `error`, or `None` to raise it.

    `attempt` counts from 0. A `Retry-After` the response sent is waited out, unless it is longer than
    `max_retry_delay`. Otherwise the wait is `backoff`.
    """
    if attempt >= max_retries:
        return None
    if isinstance(error, APIConnectionError):
        return backoff(attempt + 1)
    if not _is_retryable_status(error.status, error.kind):
        return None
    retry_after = parse_retry_after(error.headers)
    if retry_after is None:
        return backoff(attempt + 1)
    return retry_after if retry_after <= max_retry_delay else None


def _is_retryable_status(status: int, kind: str) -> bool:
    """Whether a failed response is worth retrying: a 429 other than `quota_exceeded`, or any 5xx."""
    if status == 429:
        return kind != "quota_exceeded"
    return status >= 500


def backoff(retry: int, rand: Callable[[], float] = random.random) -> float:
    """Seconds to wait before retry number `retry`, from 1: 0.5 s doubling up to 8 s, jittered down by up to a quarter.

    `rand` returns a number in [0, 1), and decides the jitter.
    """
    delay = min(_INITIAL_BACKOFF * 2.0 ** (retry - 1), _MAX_BACKOFF)
    return delay * (1 - rand() * 0.25)
