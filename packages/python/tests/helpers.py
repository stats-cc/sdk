from __future__ import annotations

import json
from collections.abc import Callable, Sequence
from dataclasses import dataclass, field
from typing import Any

import httpx

from statscc import AsyncStatsCC, StatsCC

Handler = Callable[[httpx.Request], httpx.Response]


@dataclass
class MockAPI:
    """An httpx transport that records every request and answers from a handler or a queue of responses."""

    answer: Handler | Sequence[httpx.Response]
    requests: list[httpx.Request] = field(default_factory=list)

    def handle(self, request: httpx.Request) -> httpx.Response:
        request.read()
        self.requests.append(request)
        if callable(self.answer):
            return self.answer(request)
        index = len(self.requests) - 1
        if index >= len(self.answer):
            raise AssertionError(f"no response queued for request {index + 1}")
        return self.answer[index]

    def client(self, api_key: str | None = "scc_test", **options: Any) -> StatsCC:
        return StatsCC(api_key, http_client=httpx.Client(transport=httpx.MockTransport(self.handle)), **options)

    def async_client(self, api_key: str | None = "scc_test", **options: Any) -> AsyncStatsCC:
        return AsyncStatsCC(
            api_key, http_client=httpx.AsyncClient(transport=httpx.MockTransport(self.handle)), **options
        )

    @property
    def last(self) -> httpx.Request:
        return self.requests[-1]


def json_response(body: object, status: int = 200, headers: dict[str, str] | None = None) -> httpx.Response:
    return httpx.Response(status, json=body, headers=headers)


REQUEST_ID = "req_01jcq7w8zk5m3n4p6r8t0v2x4z"
"""The `request_id` every `api_error` body carries."""


def api_error(status: int, kind: str, headers: dict[str, str] | None = None, **extra: object) -> httpx.Response:
    return json_response(
        {"kind": kind, "message": f"{kind} message", "request_id": REQUEST_ID, **extra}, status, headers
    )


def body_of(request: httpx.Request) -> object:
    return json.loads(request.content) if request.content else None


class Sleeps:
    """Records the waits between attempts instead of sleeping."""

    def __init__(self) -> None:
        self.calls: list[float] = []

    def __call__(self, seconds: float) -> None:
        self.calls.append(seconds)

    async def async_sleep(self, seconds: float) -> None:
        self.calls.append(seconds)


def record_sleeps(client: StatsCC | AsyncStatsCC) -> Sleeps:
    sleeps = Sleeps()
    transport: Any = client._transport  # pyright: ignore[reportPrivateUsage]
    transport.sleep = sleeps.async_sleep if isinstance(client, AsyncStatsCC) else sleeps
    return sleeps
