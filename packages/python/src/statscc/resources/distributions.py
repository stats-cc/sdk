"""The `distributions` resource: how ranked players spread across the ranks, and the Community Wrapped."""

from __future__ import annotations

from functools import cached_property

from typing_extensions import Unpack

from .._models import parse
from .._resource import AsyncAPIResource, SyncAPIResource, async_with_response, with_response
from .._types import RequestOptions
from ..types.params import GetRankDistributionParams
from ..types.siege import RankDistributionEntity, WrappedCommunity

__all__ = ["AsyncDistributions", "AsyncDistributionsWithResponse", "Distributions", "DistributionsWithResponse"]


class Distributions(SyncAPIResource):
    """Rank distributions and the Community Wrapped. Need a key with the `leaderboards` scope."""

    def get_ranks(
        self, *, options: RequestOptions | None = None, **params: Unpack[GetRankDistributionParams]
    ) -> RankDistributionEntity:
        """`GET /v2/distributions/ranks`: how many ranked players hold each rank in a season."""
        raw = self._request("GET", "/v2/distributions/ranks", query=params, options=options)
        return parse(RankDistributionEntity, raw.data)

    def get_wrapped(self, *, options: RequestOptions | None = None) -> WrappedCommunity:
        """`GET /v2/distributions/wrapped`: the whole Siege community's stats.cc Wrapped, its year in review."""
        raw = self._request("GET", "/v2/distributions/wrapped", options=options)
        return parse(WrappedCommunity, raw.data)

    @cached_property
    def with_response(self) -> DistributionsWithResponse:
        """The same methods, returning the body together with the response's metadata."""
        return DistributionsWithResponse(self)


class AsyncDistributions(AsyncAPIResource):
    """Rank distributions and the Community Wrapped. Need a key with the `leaderboards` scope."""

    async def get_ranks(
        self, *, options: RequestOptions | None = None, **params: Unpack[GetRankDistributionParams]
    ) -> RankDistributionEntity:
        """`GET /v2/distributions/ranks`: how many ranked players hold each rank in a season."""
        raw = await self._request("GET", "/v2/distributions/ranks", query=params, options=options)
        return parse(RankDistributionEntity, raw.data)

    async def get_wrapped(self, *, options: RequestOptions | None = None) -> WrappedCommunity:
        """`GET /v2/distributions/wrapped`: the whole Siege community's stats.cc Wrapped, its year in review."""
        raw = await self._request("GET", "/v2/distributions/wrapped", options=options)
        return parse(WrappedCommunity, raw.data)

    @cached_property
    def with_response(self) -> AsyncDistributionsWithResponse:
        """The same methods, returning the body together with the response's metadata."""
        return AsyncDistributionsWithResponse(self)


class DistributionsWithResponse:
    """`Distributions` methods that return an `APIResponse`."""

    def __init__(self, distributions: Distributions) -> None:
        self.get_ranks = with_response(distributions.get_ranks)
        self.get_wrapped = with_response(distributions.get_wrapped)


class AsyncDistributionsWithResponse:
    """`AsyncDistributions` methods that return an `APIResponse`."""

    def __init__(self, distributions: AsyncDistributions) -> None:
        self.get_ranks = async_with_response(distributions.get_ranks)
        self.get_wrapped = async_with_response(distributions.get_wrapped)
