from __future__ import annotations

from functools import cached_property

from typing_extensions import Unpack

from .._models import parse
from .._resource import AsyncAPIResource, SyncAPIResource, async_with_response, with_response
from .._types import RequestOptions
from ..types.params import GetBanTimelineParams
from ..types.siege import BanTimelineEntity

__all__ = ["AsyncBans", "AsyncBansWithResponse", "Bans", "BansWithResponse"]


class Bans(SyncAPIResource):
    """Bans. Open without a key; a request with a key needs the `bans` scope."""

    def get_timeline(
        self, *, options: RequestOptions | None = None, **params: Unpack[GetBanTimelineParams]
    ) -> BanTimelineEntity:
        """`GET /v2/bans/timeline`: ban counts per reason per UTC bucket."""
        raw = self._request("GET", "/v2/bans/timeline", query=params, options=options)
        return parse(BanTimelineEntity, raw.data)

    @cached_property
    def with_response(self) -> BansWithResponse:
        """The same methods, returning the body together with the response's metadata."""
        return BansWithResponse(self)


class AsyncBans(AsyncAPIResource):
    """Bans. Open without a key; a request with a key needs the `bans` scope."""

    async def get_timeline(
        self, *, options: RequestOptions | None = None, **params: Unpack[GetBanTimelineParams]
    ) -> BanTimelineEntity:
        """`GET /v2/bans/timeline`: ban counts per reason per UTC bucket."""
        raw = await self._request("GET", "/v2/bans/timeline", query=params, options=options)
        return parse(BanTimelineEntity, raw.data)

    @cached_property
    def with_response(self) -> AsyncBansWithResponse:
        """The same methods, returning the body together with the response's metadata."""
        return AsyncBansWithResponse(self)


class BansWithResponse:
    """`Bans` methods that return an `APIResponse`."""

    def __init__(self, bans: Bans) -> None:
        self.get_timeline = with_response(bans.get_timeline)


class AsyncBansWithResponse:
    """`AsyncBans` methods that return an `APIResponse`."""

    def __init__(self, bans: AsyncBans) -> None:
        self.get_timeline = async_with_response(bans.get_timeline)
