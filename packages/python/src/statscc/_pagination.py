"""Pages of a list operation, and the rules each operation follows to find the next page."""

from __future__ import annotations

from collections.abc import AsyncIterator, Awaitable, Callable, Generator, Iterator, Mapping
from dataclasses import dataclass
from typing import Any, Generic, Protocol, TypeVar

from ._response import ResponseMeta

BodyT = TypeVar("BodyT")
ItemT = TypeVar("ItemT")

Query = Mapping[str, object]


class _Paginated(Protocol):
    @property
    def pagination(self) -> _Pagination: ...


class _Pagination(Protocol):
    @property
    def page(self) -> int: ...

    @property
    def total_pages(self) -> int: ...


@dataclass(frozen=True)
class PageRules(Generic[BodyT, ItemT]):
    """How a list operation pages: the body a page parses into, the items on it, and the query of the next page."""

    parse: Callable[[object], BodyT]
    items: Callable[[BodyT], list[ItemT]]
    next_query: Callable[[BodyT, Query], Query | None]


class SyncPage(Generic[BodyT, ItemT]):
    """One page of a list operation.

    `data` is the page's body and `items` the entries on it. Iterating the page walks every item across pages,
    fetching each page as the previous one runs out, and `iter_pages()` walks the pages themselves.
    """

    def __init__(
        self,
        data: BodyT,
        response: ResponseMeta,
        query: Query,
        fetch: Callable[[Query], tuple[BodyT, ResponseMeta]],
        rules: PageRules[BodyT, ItemT],
    ) -> None:
        self.data = data
        """The page's parsed body."""
        self.response = response
        """Status, headers, request id, rate-limit and quota state of the response that carried this page."""
        self._query = query
        self._fetch = fetch
        self._rules = rules

    @property
    def items(self) -> list[ItemT]:
        """The entries on this page."""
        return self._rules.items(self.data)

    def has_next_page(self) -> bool:
        """Whether another page follows this one."""
        return self._rules.next_query(self.data, self._query) is not None

    def get_next_page(self) -> SyncPage[BodyT, ItemT] | None:
        """Fetch the page after this one, or return `None` on the last page."""
        query = self._rules.next_query(self.data, self._query)
        if query is None:
            return None
        data, response = self._fetch(query)
        return SyncPage(data, response, query, self._fetch, self._rules)

    def iter_pages(self) -> Iterator[SyncPage[BodyT, ItemT]]:
        """Every page, starting with this one."""
        page: SyncPage[BodyT, ItemT] | None = self

        while page is not None:
            yield page
            page = page.get_next_page()

    def __iter__(self) -> Iterator[ItemT]:
        for page in self.iter_pages():
            yield from page.items

    def __repr__(self) -> str:
        return f"{type(self).__name__}(items={len(self.items)}, has_next_page={self.has_next_page()})"


class AsyncPage(Generic[BodyT, ItemT]):
    """One page of a list operation.

    `data` is the page's body and `items` the entries on it. `async for` over the page walks every item across pages,
    fetching each page as the previous one runs out, and `iter_pages()` walks the pages themselves.
    """

    def __init__(
        self,
        data: BodyT,
        response: ResponseMeta,
        query: Query,
        fetch: Callable[[Query], Awaitable[tuple[BodyT, ResponseMeta]]],
        rules: PageRules[BodyT, ItemT],
    ) -> None:
        self.data = data
        """The page's parsed body."""
        self.response = response
        """Status, headers, request id, rate-limit and quota state of the response that carried this page."""
        self._query = query
        self._fetch = fetch
        self._rules = rules

    @property
    def items(self) -> list[ItemT]:
        """The entries on this page."""
        return self._rules.items(self.data)

    def has_next_page(self) -> bool:
        """Whether another page follows this one."""
        return self._rules.next_query(self.data, self._query) is not None

    async def get_next_page(self) -> AsyncPage[BodyT, ItemT] | None:
        """Fetch the page after this one, or return `None` on the last page."""
        query = self._rules.next_query(self.data, self._query)
        if query is None:
            return None
        data, response = await self._fetch(query)
        return AsyncPage(data, response, query, self._fetch, self._rules)

    async def iter_pages(self) -> AsyncIterator[AsyncPage[BodyT, ItemT]]:
        """Every page, starting with this one."""
        page: AsyncPage[BodyT, ItemT] | None = self

        while page is not None:
            yield page
            page = await page.get_next_page()

    async def __aiter__(self) -> AsyncIterator[ItemT]:
        async for page in self.iter_pages():
            for item in page.items:
                yield item

    def __repr__(self) -> str:
        return f"{type(self).__name__}(items={len(self.items)}, has_next_page={self.has_next_page()})"


class AsyncPaginator(Generic[BodyT, ItemT]):
    """What an async list method returns: `await` it for the first page, or `async for` over it for every item."""

    def __init__(
        self,
        query: Query,
        fetch: Callable[[Query], Awaitable[tuple[BodyT, ResponseMeta]]],
        rules: PageRules[BodyT, ItemT],
    ) -> None:
        self._query = query
        self._fetch = fetch
        self._rules = rules

    async def _first(self) -> AsyncPage[BodyT, ItemT]:
        data, response = await self._fetch(self._query)
        return AsyncPage(data, response, self._query, self._fetch, self._rules)

    def __await__(self) -> Generator[Any, None, AsyncPage[BodyT, ItemT]]:
        return self._first().__await__()

    async def __aiter__(self) -> AsyncIterator[ItemT]:
        page = await self._first()

        async for item in page:
            yield item


def next_page_number(body: _Paginated, query: Query) -> Query | None:
    """Return the following page of a page-numbered list, until `pagination.total_pages`."""
    current, total = body.pagination.page, body.pagination.total_pages
    return {**query, "page": current + 1} if current < total else None
