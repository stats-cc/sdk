"""The `items` resource: marketplace items."""

from __future__ import annotations

from functools import cached_property

from typing_extensions import Unpack

from .._models import parse
from .._pagination import AsyncPaginator, PageRules, SyncPage, next_page_number
from .._resource import AsyncAPIResource, SyncAPIResource, async_with_response, with_response
from .._transport import segment
from .._types import RequestOptions
from ..types.params import SearchItemsParams
from ..types.siege import ItemEntity, ItemsEntity

__all__ = ["AsyncItems", "AsyncItemsWithResponse", "Items", "ItemsPage", "ItemsWithResponse"]

ItemsPage = SyncPage[ItemsEntity, ItemEntity]
"""A page of items. Iterate it to walk every item across pages."""

_RULES: PageRules[ItemsEntity, ItemEntity] = PageRules(
    parse=lambda data: parse(ItemsEntity, data), items=lambda page: page.items, next_query=next_page_number
)


class Items(SyncAPIResource):
    """Marketplace items. Need a key with the `items` scope."""

    def search(self, *, options: RequestOptions | None = None, **params: Unpack[SearchItemsParams]) -> ItemsPage:
        """`GET /v2/items`: a page of items by name, type and tag. Iterate the page to walk every item."""
        return self._page("/v2/items", params, _RULES, options)

    def get(self, item_id: str, *, options: RequestOptions | None = None) -> ItemEntity:
        """`GET /v2/items/{item_id}`: one item by Ubisoft's id for it."""
        raw = self._request("GET", f"/v2/items/{segment(item_id)}", options=options)
        return parse(ItemEntity, raw.data)

    @cached_property
    def with_response(self) -> ItemsWithResponse:
        """The same methods, returning the body, or a list's first page, together with the response's metadata."""
        return ItemsWithResponse(self)


class AsyncItems(AsyncAPIResource):
    """Marketplace items. Need a key with the `items` scope."""

    def search(
        self, *, options: RequestOptions | None = None, **params: Unpack[SearchItemsParams]
    ) -> AsyncPaginator[ItemsEntity, ItemEntity]:
        """`GET /v2/items`: `await` for a page of items by name, type and tag, or `async for` to walk every item."""
        return self._paginator("/v2/items", params, _RULES, options)

    async def get(self, item_id: str, *, options: RequestOptions | None = None) -> ItemEntity:
        """`GET /v2/items/{item_id}`: one item by Ubisoft's id for it."""
        raw = await self._request("GET", f"/v2/items/{segment(item_id)}", options=options)
        return parse(ItemEntity, raw.data)

    @cached_property
    def with_response(self) -> AsyncItemsWithResponse:
        """The same methods, returning the body, or a list's first page, together with the response's metadata."""
        return AsyncItemsWithResponse(self)


class ItemsWithResponse:
    """`Items` methods that return an `APIResponse`."""

    def __init__(self, items: Items) -> None:
        self.search = with_response(items.search)
        self.get = with_response(items.get)


class AsyncItemsWithResponse:
    """`AsyncItems` methods that return an `APIResponse`."""

    def __init__(self, items: AsyncItems) -> None:
        self.search = async_with_response(items.search)
        self.get = async_with_response(items.get)
