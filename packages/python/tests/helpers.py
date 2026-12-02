"""The stand-in API the tests run the real client against, and the captured responses it answers with."""

from __future__ import annotations

import json
from collections.abc import Callable, Sequence
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

import httpx

from statscc import AsyncStatsCC, StatsCC

FIXTURES = Path(__file__).resolve().parent / "fixtures"

Handler = Callable[[httpx.Request], httpx.Response]


@dataclass
class FakeAPI:
    """Stands in for the Siege API below the client, through the `httpx.MockTransport` a client takes as `http_client`.

    Each request the client sends is recorded and answered from `answer`: a handler, or a queue of responses served in
    order.
    """

    answer: Handler | Sequence[httpx.Response]
    requests: list[httpx.Request] = field(default_factory=list[httpx.Request])

    @property
    def last(self) -> httpx.Request:
        return self.requests[-1]

    @property
    def transport(self) -> httpx.MockTransport:
        return httpx.MockTransport(self._handle)

    def client(self, api_key: str | None = "scc_test", **options: Any) -> StatsCC:
        return StatsCC(api_key, http_client=httpx.Client(transport=self.transport), **options)

    def async_client(self, api_key: str | None = "scc_test", **options: Any) -> AsyncStatsCC:
        return AsyncStatsCC(api_key, http_client=httpx.AsyncClient(transport=self.transport), **options)

    def _handle(self, request: httpx.Request) -> httpx.Response:
        request.read()
        self.requests.append(request)
        if callable(self.answer):
            return self.answer(request)
        index = len(self.requests) - 1
        if index >= len(self.answer):
            raise AssertionError(f"no response queued for request {index + 1}")
        return self.answer[index]


def captured(name: str, **headers: str) -> httpx.Response:
    """A response captured from the API, from `fixtures/responses/<name>.json`, with any header overridden."""
    recorded = json.loads((FIXTURES / "responses" / f"{name}.json").read_text(encoding="utf-8"))
    merged = {**recorded["headers"], **{key.replace("_", "-"): value for key, value in headers.items()}}
    return httpx.Response(recorded["status"], json=recorded["body"], headers=merged)


def webhook_body(name: str) -> str:
    """A sample webhook body written to an event's documented shape, from `fixtures/webhooks/<name>.json`."""
    return (FIXTURES / "webhooks" / f"{name}.json").read_text(encoding="utf-8")


def delivery(event: str) -> dict[str, Any]:
    """A request the webhooks service delivered, captured from `fixtures/webhooks/delivery-<event>.json`.

    It holds the headers, the raw body and the signing secret of the endpoint it went to.
    """
    loaded: dict[str, Any] = json.loads((FIXTURES / "webhooks" / f"delivery-{event}.json").read_text(encoding="utf-8"))
    return loaded


def json_response(body: object, headers: dict[str, str] | None = None) -> httpx.Response:
    return httpx.Response(200, json=body, headers=headers)


def body_of(request: httpx.Request) -> object:
    return json.loads(request.content) if request.content else None
