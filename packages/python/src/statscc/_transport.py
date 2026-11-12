"""Building requests, sending them with retries, and turning responses into data or errors."""

from __future__ import annotations

import asyncio
import json
import time
from collections.abc import Callable, Generator, Mapping
from contextlib import contextmanager
from contextvars import ContextVar
from dataclasses import dataclass, field
from datetime import datetime
from typing import Literal
from urllib.parse import quote

import httpx

from ._exceptions import APIConnectionError, APIError, APITimeoutError, StatsCCError, make_api_error
from ._response import ResponseMeta
from ._retry import is_retryable_status, retry_delay
from ._types import RequestOptions, Timeout
from ._version import __version__

Method = Literal["GET", "POST", "PUT", "DELETE"]

USER_AGENT = f"stats-cc-sdk-python/{__version__}"

_captured: ContextVar[list[ResponseMeta] | None] = ContextVar("statscc_captured", default=None)


@dataclass(frozen=True)
class Settings:
    """What a client resolved from its options."""

    api_key: str | None
    base_url: str
    timeout: Timeout
    max_retries: int
    max_retry_delay: float
    headers: Mapping[str, str]


@dataclass(frozen=True)
class RequestSpec:
    """One API call, as a resource describes it."""

    method: Method
    path: str
    query: Mapping[str, object] | None = None
    headers: Mapping[str, str | None] | None = None
    body: object = None
    has_body: bool = False


@dataclass(frozen=True)
class RawResponse:
    """A successful response: its parsed JSON body and what it said about itself."""

    data: object
    meta: ResponseMeta


@dataclass
class ResponseState:
    """The latest response a client received, shared by the client and every copy made with `with_options`."""

    last: ResponseMeta | None = field(default=None)


@dataclass(frozen=True)
class _Prepared:
    method: Method
    url: str
    params: httpx.QueryParams
    headers: dict[str, str]
    content: bytes | None
    timeout: httpx.Timeout
    max_retries: int


def segment(value: str | int) -> str:
    """Percent-encode one path segment."""
    return quote(str(value), safe="")


@contextmanager
def capture_responses() -> Generator[list[ResponseMeta], None, None]:
    """Collect the metadata of every successful response received in this context."""
    captured: list[ResponseMeta] = []
    token = _captured.set(captured)
    try:
        yield captured
    finally:
        _captured.reset(token)


def _prepare(settings: Settings, spec: RequestSpec, options: RequestOptions | None) -> _Prepared:
    options = options or {}
    headers: dict[str, str] = {"accept": "application/json", "user-agent": USER_AGENT}
    if settings.api_key is not None:
        headers["x-api-key"] = settings.api_key
    if spec.has_body:
        headers["content-type"] = "application/json"
    for source in (settings.headers, spec.headers or {}, options.get("headers") or {}):
        for key, value in source.items():
            if value is None:
                headers.pop(key.lower(), None)
            else:
                headers[key.lower()] = value
    timeout = options.get("timeout", settings.timeout)
    return _Prepared(
        method=spec.method,
        url=settings.base_url.rstrip("/") + spec.path,
        params=httpx.QueryParams(_query(spec.query)),
        headers=headers,
        content=json.dumps(spec.body, separators=(",", ":")).encode() if spec.has_body else None,
        timeout=timeout if isinstance(timeout, httpx.Timeout) else httpx.Timeout(timeout),
        max_retries=options.get("max_retries", settings.max_retries),
    )


def _query(query: Mapping[str, object] | None) -> list[tuple[str, str | int | float | bool | None]]:
    """Query pairs: `None` left out, booleans as `true` and `false`, and a list or tuple sent once per value."""
    pairs: list[tuple[str, str | int | float | bool | None]] = []
    for key, value in (query or {}).items():
        values: list[object] = list(value) if isinstance(value, list | tuple) else [value]  # pyright: ignore[reportUnknownArgumentType]
        pairs.extend((key, _scalar(item)) for item in values if item is not None)
    return pairs


def _scalar(value: object) -> str:
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, datetime):
        return value.isoformat()
    return str(value)


def _read_body(response: httpx.Response) -> object:
    if response.status_code == 204 or not response.content:
        return None
    text = response.text
    if "json" not in response.headers.get("content-type", ""):
        return text
    try:
        return json.loads(text)
    except ValueError:
        if response.is_success:
            raise StatsCCError(f"The API answered {response.status_code} with a body that is not JSON") from None
        return text


class _Outcome:
    """What one attempt came to: data to return, an error to raise, or a delay before the next attempt."""

    def __init__(self, result: RawResponse | None = None, error: Exception | None = None, delay: float = 0.0):
        self.result = result
        self.error = error
        self.delay = delay


def _judge_response(
    response: httpx.Response,
    attempt: int,
    prepared: _Prepared,
    settings: Settings,
    state: ResponseState,
) -> _Outcome:
    meta = ResponseMeta.from_response(response)
    state.last = meta
    if response.is_success:
        captured = _captured.get()
        if captured is not None:
            captured.append(meta)
        return _Outcome(result=RawResponse(data=_read_body(response), meta=meta))
    try:
        body = _read_body(response)
    except StatsCCError:
        body = None
    error: APIError = make_api_error(response.status_code, response.headers, body, meta.rate_limit, meta.quota)
    if attempt >= prepared.max_retries or not is_retryable_status(error.status, error.kind):
        return _Outcome(error=error)
    delay = retry_delay(attempt + 1, response.headers)
    if delay > settings.max_retry_delay:
        return _Outcome(error=error)
    return _Outcome(delay=delay)


def _judge_failure(failure: httpx.TransportError, attempt: int, prepared: _Prepared) -> _Outcome:
    error: APIConnectionError
    if isinstance(failure, httpx.TimeoutException):
        error = APITimeoutError("Request timed out")
    else:
        error = APIConnectionError("Connection to the API failed")
    error.__cause__ = failure
    if attempt >= prepared.max_retries:
        return _Outcome(error=error)
    return _Outcome(delay=retry_delay(attempt + 1, None))


class SyncTransport:
    """Sends requests over an `httpx.Client`, retrying as the client's settings say."""

    sleep: Callable[[float], None] = staticmethod(time.sleep)

    def __init__(self, http: httpx.Client, settings: Settings, state: ResponseState) -> None:
        self.http = http
        self.settings = settings
        self.state = state

    def request(self, spec: RequestSpec, options: RequestOptions | None = None) -> RawResponse:
        """Send a request, retrying a 429, a 5xx, a timeout or a connection failure."""
        prepared = _prepare(self.settings, spec, options)
        attempt = 0
        while True:
            try:
                response = self.http.request(
                    prepared.method,
                    prepared.url,
                    params=prepared.params,
                    headers=prepared.headers,
                    content=prepared.content,
                    timeout=prepared.timeout,
                )
            except httpx.TransportError as failure:
                outcome = _judge_failure(failure, attempt, prepared)
            else:
                outcome = _judge_response(response, attempt, prepared, self.settings, self.state)
            if outcome.result is not None:
                return outcome.result
            if outcome.error is not None:
                raise outcome.error
            self.sleep(outcome.delay)
            attempt += 1


class AsyncTransport:
    """Sends requests over an `httpx.AsyncClient`, retrying as the client's settings say."""

    def __init__(self, http: httpx.AsyncClient, settings: Settings, state: ResponseState) -> None:
        self.http = http
        self.settings = settings
        self.state = state

    async def sleep(self, seconds: float) -> None:
        """Wait between attempts."""
        await asyncio.sleep(seconds)

    async def request(self, spec: RequestSpec, options: RequestOptions | None = None) -> RawResponse:
        """Send a request, retrying a 429, a 5xx, a timeout or a connection failure."""
        prepared = _prepare(self.settings, spec, options)
        attempt = 0
        while True:
            try:
                response = await self.http.request(
                    prepared.method,
                    prepared.url,
                    params=prepared.params,
                    headers=prepared.headers,
                    content=prepared.content,
                    timeout=prepared.timeout,
                )
            except httpx.TransportError as failure:
                outcome = _judge_failure(failure, attempt, prepared)
            else:
                outcome = _judge_response(response, attempt, prepared, self.settings, self.state)
            if outcome.result is not None:
                return outcome.result
            if outcome.error is not None:
                raise outcome.error
            await self.sleep(outcome.delay)
            attempt += 1
