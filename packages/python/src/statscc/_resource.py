from __future__ import annotations

import functools
from collections.abc import Awaitable, Callable, Mapping
from typing import ParamSpec, TypeVar

from ._response import APIResponse
from ._transport import AsyncTransport, Method, RawResponse, RequestSpec, SyncTransport, capture_responses
from ._types import NOT_GIVEN, NotGiven, RequestOptions

P = ParamSpec("P")
T = TypeVar("T")


def _spec(
    method: Method,
    path: str,
    query: Mapping[str, object] | None,
    headers: Mapping[str, str | None] | None,
    body: object,
) -> RequestSpec:
    if isinstance(body, NotGiven):
        return RequestSpec(method=method, path=path, query=query, headers=headers)
    return RequestSpec(method=method, path=path, query=query, headers=headers, body=body, has_body=True)


class SyncAPIResource:
    """Base of every synchronous resource: holds the client's transport."""

    def __init__(self, transport: SyncTransport) -> None:
        self._transport = transport

    def _request(
        self,
        method: Method,
        path: str,
        *,
        query: Mapping[str, object] | None = None,
        headers: Mapping[str, str | None] | None = None,
        body: object = NOT_GIVEN,
        options: RequestOptions | None = None,
    ) -> RawResponse:
        return self._transport.request(_spec(method, path, query, headers, body), options)


class AsyncAPIResource:
    """Base of every asynchronous resource: holds the client's transport."""

    def __init__(self, transport: AsyncTransport) -> None:
        self._transport = transport

    async def _request(
        self,
        method: Method,
        path: str,
        *,
        query: Mapping[str, object] | None = None,
        headers: Mapping[str, str | None] | None = None,
        body: object = NOT_GIVEN,
        options: RequestOptions | None = None,
    ) -> RawResponse:
        return await self._transport.request(_spec(method, path, query, headers, body), options)


def with_response(method: Callable[P, T]) -> Callable[P, APIResponse[T]]:
    """Wrap a method so it returns its body together with the response's metadata."""

    @functools.wraps(method)
    def wrapped(*args: P.args, **kwargs: P.kwargs) -> APIResponse[T]:
        with capture_responses() as captured:
            data = method(*args, **kwargs)
        return APIResponse(data=data, response=captured[-1])

    return wrapped


def async_with_response(method: Callable[P, Awaitable[T]]) -> Callable[P, Awaitable[APIResponse[T]]]:
    """Wrap an async method so it returns its body together with the response's metadata."""

    @functools.wraps(method)
    async def wrapped(*args: P.args, **kwargs: P.kwargs) -> APIResponse[T]:
        with capture_responses() as captured:
            data = await method(*args, **kwargs)
        return APIResponse(data=data, response=captured[-1])

    return wrapped
