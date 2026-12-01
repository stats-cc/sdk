"""The `matches` resource: single matches, batches and the most recent games."""

from __future__ import annotations

from functools import cached_property

from typing_extensions import Unpack

from .._models import parse, parse_list
from .._resource import AsyncAPIResource, SyncAPIResource, async_with_response, with_response
from .._transport import segment
from .._types import RequestOptions
from ..types.params import BatchMatchesParams
from ..types.siege import MatchDetailsEntity, MinimalMatchEntity

__all__ = ["AsyncMatches", "AsyncMatchesWithResponse", "Matches", "MatchesWithResponse"]


class Matches(SyncAPIResource):
    """Matches. Needs the `matches` scope."""

    def get(self, match_id: str, *, options: RequestOptions | None = None) -> MatchDetailsEntity:
        """`GET /v2/matches/{match_id}`: one match with its rounds and every participating profile."""
        raw = self._request("GET", f"/v2/matches/{segment(match_id)}", options=options)
        return parse(MatchDetailsEntity, raw.data)

    def batch(
        self, *, options: RequestOptions | None = None, **body: Unpack[BatchMatchesParams]
    ) -> list[MinimalMatchEntity]:
        """`POST /v2/matches/batch`: a minimal view of up to 10 matches. Counts once against the quota."""
        raw = self._request("POST", "/v2/matches/batch", body=_body(body), options=options)
        return parse_list(MinimalMatchEntity, raw.data)

    def list_recent(self, *, options: RequestOptions | None = None) -> list[MatchDetailsEntity]:
        """`GET /v2/matches/recent`: the most recent ranked and quick match games."""
        raw = self._request("GET", "/v2/matches/recent", options=options)
        return parse_list(MatchDetailsEntity, raw.data)

    @cached_property
    def with_response(self) -> MatchesWithResponse:
        """The same methods, returning the body together with the response's metadata."""
        return MatchesWithResponse(self)


class AsyncMatches(AsyncAPIResource):
    """Matches. Needs the `matches` scope."""

    async def get(self, match_id: str, *, options: RequestOptions | None = None) -> MatchDetailsEntity:
        """`GET /v2/matches/{match_id}`: one match with its rounds and every participating profile."""
        raw = await self._request("GET", f"/v2/matches/{segment(match_id)}", options=options)
        return parse(MatchDetailsEntity, raw.data)

    async def batch(
        self, *, options: RequestOptions | None = None, **body: Unpack[BatchMatchesParams]
    ) -> list[MinimalMatchEntity]:
        """`POST /v2/matches/batch`: a minimal view of up to 10 matches. Counts once against the quota."""
        raw = await self._request("POST", "/v2/matches/batch", body=_body(body), options=options)
        return parse_list(MinimalMatchEntity, raw.data)

    async def list_recent(self, *, options: RequestOptions | None = None) -> list[MatchDetailsEntity]:
        """`GET /v2/matches/recent`: the most recent ranked and quick match games."""
        raw = await self._request("GET", "/v2/matches/recent", options=options)
        return parse_list(MatchDetailsEntity, raw.data)

    @cached_property
    def with_response(self) -> AsyncMatchesWithResponse:
        """The same methods, returning the body together with the response's metadata."""
        return AsyncMatchesWithResponse(self)


class MatchesWithResponse:
    """`Matches` methods that return an `APIResponse`."""

    def __init__(self, matches: Matches) -> None:
        self.get = with_response(matches.get)
        self.batch = with_response(matches.batch)
        self.list_recent = with_response(matches.list_recent)


class AsyncMatchesWithResponse:
    """`AsyncMatches` methods that return an `APIResponse`."""

    def __init__(self, matches: AsyncMatches) -> None:
        self.get = async_with_response(matches.get)
        self.batch = async_with_response(matches.batch)
        self.list_recent = async_with_response(matches.list_recent)


def _body(body: BatchMatchesParams) -> dict[str, object]:
    return {"match_ids": list(body["match_ids"])}
