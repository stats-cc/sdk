"""The `stats` resource: site-wide figures."""

from __future__ import annotations

from functools import cached_property

from .._models import parse
from .._resource import AsyncAPIResource, SyncAPIResource, async_with_response, with_response
from .._types import RequestOptions
from ..types.siege import StatsEntity

__all__ = ["AsyncStats", "AsyncStatsWithResponse", "Stats", "StatsWithResponse"]


class Stats(SyncAPIResource):
    """Site-wide stats. Need a key with the `matches` scope."""

    def get(self, *, options: RequestOptions | None = None) -> StatsEntity:
        """`GET /v2/stats`: how many players stats.cc tracks and how many are playing now.

        The figures refresh about every minute.
        """
        raw = self._request("GET", "/v2/stats", options=options)
        return parse(StatsEntity, raw.data)

    @cached_property
    def with_response(self) -> StatsWithResponse:
        """The same methods, returning the body together with the response's metadata."""
        return StatsWithResponse(self)


class AsyncStats(AsyncAPIResource):
    """Site-wide stats. Need a key with the `matches` scope."""

    async def get(self, *, options: RequestOptions | None = None) -> StatsEntity:
        """`GET /v2/stats`: how many players stats.cc tracks and how many are playing now.

        The figures refresh about every minute.
        """
        raw = await self._request("GET", "/v2/stats", options=options)
        return parse(StatsEntity, raw.data)

    @cached_property
    def with_response(self) -> AsyncStatsWithResponse:
        """The same methods, returning the body together with the response's metadata."""
        return AsyncStatsWithResponse(self)


class StatsWithResponse:
    """`Stats` methods that return an `APIResponse`."""

    def __init__(self, stats: Stats) -> None:
        self.get = with_response(stats.get)


class AsyncStatsWithResponse:
    """`AsyncStats` methods that return an `APIResponse`."""

    def __init__(self, stats: AsyncStats) -> None:
        self.get = async_with_response(stats.get)
