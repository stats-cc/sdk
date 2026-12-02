"""Building requests, sending them with retries, and turning responses into data or errors."""

from __future__ import annotations

import asyncio
import json
import time
from collections.abc import Generator, Mapping
from contextlib import contextmanager
from contextvars import ContextVar
from dataclasses import dataclass, field
from datetime import datetime
from typing import Literal
from urllib.parse import quote

import httpx

from ._exceptions import APIConnectionError, APIError, APITimeoutError, StatsCCError, make_api_error
from ._response import ResponseMeta
from ._retry import retry_wait
from ._types import RequestOptions, Timeout
from ._version import __version__

Method = Literal["GET", "POST", "PUT", "DELETE"]

_USER_AGENT = f"stats-cc-sdk-python/{__version__}"

_captured: ContextVar[list[ResponseMeta] | None] = ContextVar("statscc_captured", default=None)


@dataclass(frozen=True)
class Settings:
    """What a client resolved from its options."""

    api_key: str | None = field(repr=False)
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

    last: ResponseMeta | None = None


@dataclass(frozen=True)
class _Prepared:
    method: Method
    url: str
    params: httpx.QueryParams
    headers: dict[str, str] = field(repr=False)
    content: bytes | None = field(repr=False)
    timeout: httpx.Timeout
    max_retries: int


class SyncTransport:
    """Sends requests over an `httpx.Client`, retrying as the client's settings say."""

    def __init__(self, http: httpx.Client, settings: Settings, state: ResponseState) -> None:
        self._http = http
        self._settings = settings
        self._state = state

    def request(self, spec: RequestSpec, options: RequestOptions | None = None) -> RawResponse:
        """Send a request, retrying a 429, a 5xx, a timeout or a connection failure."""
        prepared = _prepare(self._settings, spec, options)
        attempt = 0

        while True:
            error: APIError | APIConnectionError
            try:
                response = self._http.request(
                    prepared.method,
                    prepared.url,
                    params=prepared.params,
                    headers=prepared.headers,
                    content=prepared.content,
                    timeout=prepared.timeout,
                )
            except httpx.TransportError as failure:
                error = _connection_error(failure)
            else:
                result = _read_response(response, self._state)
                if isinstance(result, RawResponse):
                    return result
                error = result

            wait = retry_wait(
                error, attempt, max_retries=prepared.max_retries, max_retry_delay=self._settings.max_retry_delay
            )

            if wait is None:
                raise error
            time.sleep(wait)
            attempt += 1


class AsyncTransport:
    """Sends requests over an `httpx.AsyncClient`, retrying as the client's settings say."""

    def __init__(self, http: httpx.AsyncClient, settings: Settings, state: ResponseState) -> None:
        self._http = http
        self._settings = settings
        self._state = state

    async def request(self, spec: RequestSpec, options: RequestOptions | None = None) -> RawResponse:
        """Send a request, retrying a 429, a 5xx, a timeout or a connection failure."""
        prepared = _prepare(self._settings, spec, options)
        attempt = 0

        while True:
            error: APIError | APIConnectionError
            try:
                response = await self._http.request(
                    prepared.method,
                    prepared.url,
                    params=prepared.params,
                    headers=prepared.headers,
                    content=prepared.content,
                    timeout=prepared.timeout,
                )
            except httpx.TransportError as failure:
                error = _connection_error(failure)
            else:
                result = _read_response(response, self._state)
                if isinstance(result, RawResponse):
                    return result
                error = result

            wait = retry_wait(
                error, attempt, max_retries=prepared.max_retries, max_retry_delay=self._settings.max_retry_delay
            )

            if wait is None:
                raise error
            await asyncio.sleep(wait)
            attempt += 1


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
    """Resolve a call into what `httpx` sends, the request's options winning over the call's and the client's."""
    options = options or {}
    headers: dict[str, str] = {"accept": "application/json", "user-agent": _USER_AGENT}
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


def _connection_error(failure: httpx.TransportError) -> APIConnectionError:
    error: APIConnectionError
    if isinstance(failure, httpx.TimeoutException):
        error = APITimeoutError("Request timed out")
    else:
        error = APIConnectionError("Connection to the API failed")

    error.__cause__ = failure
    return error


def _read_response(response: httpx.Response, state: ResponseState) -> RawResponse | APIError:
    """Record what the response said, then return its data, or the error a failed response stands for."""
    meta = ResponseMeta.from_response(response)
    state.last = meta
    if response.is_success:
        captured = _captured.get()
        if captured is not None:
            captured.append(meta)
        return RawResponse(data=_read_body(response), meta=meta)

    try:
        body = _read_body(response)
    except StatsCCError:
        body = None

    return make_api_error(response.status_code, response.headers, body, meta.rate_limit, meta.quota)


def _read_body(response: httpx.Response) -> object:
    """The parsed JSON body, the text of a body that is not JSON, or `None` for an empty one."""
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
