"""The option types every request takes, and `NOT_GIVEN` for an argument left out."""

from __future__ import annotations

from collections.abc import Mapping
from typing import Final, Literal

import httpx
from typing_extensions import TypedDict

Timeout = float | httpx.Timeout
"""Seconds each attempt may take, or an `httpx.Timeout` to set connect, read, write and pool limits apart."""


class RequestOptions(TypedDict, total=False):
    """Options any single request takes, overriding the client's."""

    timeout: Timeout
    """Seconds each attempt may take before it is abandoned and retried."""
    max_retries: int
    """Retries of a 429 or 5xx response, a timeout or a connection failure."""
    headers: Mapping[str, str | None]
    """Extra headers for this request. `None` leaves a header out."""


class NotGiven:
    """The type of `NOT_GIVEN`, which tells an argument left out apart from an explicit `None`."""

    _instance: NotGiven | None = None

    def __new__(cls) -> NotGiven:
        if cls._instance is None:
            cls._instance = super().__new__(cls)
        return cls._instance

    def __bool__(self) -> Literal[False]:
        return False

    def __repr__(self) -> str:
        return "NOT_GIVEN"


NOT_GIVEN: Final = NotGiven()
