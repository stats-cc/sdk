"""The base every resource builds on, and the wrappers behind each resource's `with_response`."""

from __future__ import annotations

import functools
from collections.abc import Awaitable, Callable, Mapping
from typing import ParamSpec, TypeVar

from ._pagination import AsyncPaginator, PageRules, Query, SyncPage
from ._response import APIResponse, ResponseMeta
from ._transport import AsyncTransport, Method, RawResponse, RequestSpec, SyncTransport, capture_responses
from ._types import NOT_GIVEN, NotGiven, RequestOptions

P = ParamSpec("P")
T = TypeVar("T")
BodyT = TypeVar("BodyT")
ItemT = TypeVar("ItemT")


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

    def _page(
        self, path: str, query: Query, rules: PageRules[BodyT, ItemT], options: RequestOptions | None
    ) -> SyncPage[BodyT, ItemT]:
        """Fetch the first page of a `GET` list operation, which fetches the pages after it as they are walked."""

        def fetch(page_query: Query) -> tuple[BodyT, ResponseMeta]:
            raw = self._request("GET", path, query=page_query, options=options)
            return rules.parse(raw.data), raw.meta

        data, response = fetch(query)
        return SyncPage(data, response, query, fetch, rules)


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

    def _paginator(
        self, path: str, query: Query, rules: PageRules[BodyT, ItemT], options: RequestOptions | None
    ) -> AsyncPaginator[BodyT, ItemT]:
        """Describe a `GET` list operation, fetched once it is awaited or iterated."""

        async def fetch(page_query: Query) -> tuple[BodyT, ResponseMeta]:
            raw = await self._request("GET", path, query=page_query, options=options)
            return rules.parse(raw.data), raw.meta

        return AsyncPaginator(query, fetch, rules)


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
