from __future__ import annotations

from functools import cached_property

from typing_extensions import Unpack

from .._models import parse
from .._pagination import AsyncPaginator, PageRules, Query, SyncPage, next_page_number
from .._resource import AsyncAPIResource, SyncAPIResource, async_with_response, with_response
from .._response import ResponseMeta
from .._transport import segment
from .._types import RequestOptions
from ..types.params import SearchItemsParams
from ..types.siege import ItemEntity, ItemsEntity

__all__ = ["AsyncItems", "AsyncItemsWithResponse", "Items", "ItemsWithResponse"]

_RULES: PageRules[ItemsEntity, ItemEntity] = PageRules(items=lambda page: page.items, next_query=next_page_number)


class Items(SyncAPIResource):
    """Marketplace items. Open without a key; a request with a key needs the `items` scope."""

    def search(
        self, *, options: RequestOptions | None = None, **params: Unpack[SearchItemsParams]
    ) -> SyncPage[ItemsEntity, ItemEntity]:
        """`GET /v2/items`: a page of items by name, type and tag. Iterate the page to walk every item."""

        def fetch(query: Query) -> tuple[ItemsEntity, ResponseMeta]:
            raw = self._request("GET", "/v2/items", query=query, options=options)
            return parse(ItemsEntity, raw.data), raw.meta

        data, response = fetch(params)
        return SyncPage(data, response, params, fetch, _RULES)

    def get(self, item_id: str, *, options: RequestOptions | None = None) -> ItemEntity:
        """`GET /v2/items/{item_id}`: one item by Ubisoft's id for it."""
        raw = self._request("GET", f"/v2/items/{segment(item_id)}", options=options)
        return parse(ItemEntity, raw.data)

    @cached_property
    def with_response(self) -> ItemsWithResponse:
        """The same methods, returning the body together with the response's metadata. Pages carry `response`."""
        return ItemsWithResponse(self)


class AsyncItems(AsyncAPIResource):
    """Marketplace items. Open without a key; a request with a key needs the `items` scope."""

    def search(
        self, *, options: RequestOptions | None = None, **params: Unpack[SearchItemsParams]
    ) -> AsyncPaginator[ItemsEntity, ItemEntity]:
        """`GET /v2/items`: `await` for a page of items by name, type and tag, or `async for` to walk every item."""

        async def fetch(query: Query) -> tuple[ItemsEntity, ResponseMeta]:
            raw = await self._request("GET", "/v2/items", query=query, options=options)
            return parse(ItemsEntity, raw.data), raw.meta

        return AsyncPaginator(params, fetch, _RULES)

    async def get(self, item_id: str, *, options: RequestOptions | None = None) -> ItemEntity:
        """`GET /v2/items/{item_id}`: one item by Ubisoft's id for it."""
        raw = await self._request("GET", f"/v2/items/{segment(item_id)}", options=options)
        return parse(ItemEntity, raw.data)

    @cached_property
    def with_response(self) -> AsyncItemsWithResponse:
        """The same methods, returning the body together with the response's metadata. Pages carry `response`."""
        return AsyncItemsWithResponse(self)


class ItemsWithResponse:
    """`Items` methods that return an `APIResponse`."""

    def __init__(self, items: Items) -> None:
        self.get = with_response(items.get)


class AsyncItemsWithResponse:
    """`AsyncItems` methods that return an `APIResponse`."""

    def __init__(self, items: AsyncItems) -> None:
        self.get = async_with_response(items.get)
