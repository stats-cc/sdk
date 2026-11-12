from __future__ import annotations

from typing_extensions import Unpack

from .._models import parse
from .._pagination import AsyncPaginator, PageRules, Query, SyncPage, next_page_number
from .._resource import AsyncAPIResource, SyncAPIResource
from .._response import ResponseMeta
from .._transport import segment
from .._types import RequestOptions
from ..types.params import (
    GetLevelLeaderboardParams,
    GetModeLeaderboardParams,
    GetPlaylistLeaderboardParams,
    GetRankedLeaderboardParams,
    GetStandardLeaderboardParams,
)
from ..types.siege import LeaderboardEntity, LeaderboardEntryEntity

__all__ = ["AsyncLeaderboards", "LeaderboardPage", "Leaderboards"]

LeaderboardPage = SyncPage[LeaderboardEntity, LeaderboardEntryEntity]
"""A page of a leaderboard. Iterate it to walk every entry across pages."""

_RULES: PageRules[LeaderboardEntity, LeaderboardEntryEntity] = PageRules(
    items=lambda page: page.entries, next_query=next_page_number
)


class Leaderboards(SyncAPIResource):
    """Leaderboards. Open without a key; a request with a key needs the `leaderboards` scope.

    Each method returns a page. Iterate it to walk every entry across pages.
    """

    def get_ranked(
        self, *, options: RequestOptions | None = None, **params: Unpack[GetRankedLeaderboardParams]
    ) -> LeaderboardPage:
        """`GET /v2/leaderboards/ranked`: the ranked board for a stat, platform and season."""
        return self._page("/v2/leaderboards/ranked", params, options)

    def get_standard(
        self, *, options: RequestOptions | None = None, **params: Unpack[GetStandardLeaderboardParams]
    ) -> LeaderboardPage:
        """`GET /v2/leaderboards/standard`: the standard board for a stat, platform and season."""
        return self._page("/v2/leaderboards/standard", params, options)

    def get_level(
        self, *, options: RequestOptions | None = None, **params: Unpack[GetLevelLeaderboardParams]
    ) -> LeaderboardPage:
        """`GET /v2/leaderboards/level`: profiles by level on a platform, across every season."""
        return self._page("/v2/leaderboards/level", params, options)

    def get_mode(
        self, mode: str, *, options: RequestOptions | None = None, **params: Unpack[GetModeLeaderboardParams]
    ) -> LeaderboardPage:
        """`GET /v2/leaderboards/modes/{mode}`: a mode's board for a stat, platform and season."""
        return self._page(f"/v2/leaderboards/modes/{segment(mode)}", params, options)

    def get_playlist(
        self, playlist: str, *, options: RequestOptions | None = None, **params: Unpack[GetPlaylistLeaderboardParams]
    ) -> LeaderboardPage:
        """`GET /v2/leaderboards/playlists/{playlist}`: a playlist's board for a stat, platform, region and season."""
        return self._page(f"/v2/leaderboards/playlists/{segment(playlist)}", params, options)

    def _page(self, path: str, params: Query, options: RequestOptions | None) -> LeaderboardPage:
        def fetch(query: Query) -> tuple[LeaderboardEntity, ResponseMeta]:
            raw = self._request("GET", path, query=query, options=options)
            return parse(LeaderboardEntity, raw.data), raw.meta

        data, response = fetch(params)
        return SyncPage(data, response, params, fetch, _RULES)


class AsyncLeaderboards(AsyncAPIResource):
    """Leaderboards. Open without a key; a request with a key needs the `leaderboards` scope.

    `await` a method for a page, or `async for` over it to walk every entry across pages.
    """

    def get_ranked(
        self, *, options: RequestOptions | None = None, **params: Unpack[GetRankedLeaderboardParams]
    ) -> AsyncPaginator[LeaderboardEntity, LeaderboardEntryEntity]:
        """`GET /v2/leaderboards/ranked`: the ranked board for a stat, platform and season."""
        return self._page("/v2/leaderboards/ranked", params, options)

    def get_standard(
        self, *, options: RequestOptions | None = None, **params: Unpack[GetStandardLeaderboardParams]
    ) -> AsyncPaginator[LeaderboardEntity, LeaderboardEntryEntity]:
        """`GET /v2/leaderboards/standard`: the standard board for a stat, platform and season."""
        return self._page("/v2/leaderboards/standard", params, options)

    def get_level(
        self, *, options: RequestOptions | None = None, **params: Unpack[GetLevelLeaderboardParams]
    ) -> AsyncPaginator[LeaderboardEntity, LeaderboardEntryEntity]:
        """`GET /v2/leaderboards/level`: profiles by level on a platform, across every season."""
        return self._page("/v2/leaderboards/level", params, options)

    def get_mode(
        self, mode: str, *, options: RequestOptions | None = None, **params: Unpack[GetModeLeaderboardParams]
    ) -> AsyncPaginator[LeaderboardEntity, LeaderboardEntryEntity]:
        """`GET /v2/leaderboards/modes/{mode}`: a mode's board for a stat, platform and season."""
        return self._page(f"/v2/leaderboards/modes/{segment(mode)}", params, options)

    def get_playlist(
        self, playlist: str, *, options: RequestOptions | None = None, **params: Unpack[GetPlaylistLeaderboardParams]
    ) -> AsyncPaginator[LeaderboardEntity, LeaderboardEntryEntity]:
        """`GET /v2/leaderboards/playlists/{playlist}`: a playlist's board for a stat, platform, region and season."""
        return self._page(f"/v2/leaderboards/playlists/{segment(playlist)}", params, options)

    def _page(
        self, path: str, params: Query, options: RequestOptions | None
    ) -> AsyncPaginator[LeaderboardEntity, LeaderboardEntryEntity]:
        async def fetch(query: Query) -> tuple[LeaderboardEntity, ResponseMeta]:
            raw = await self._request("GET", path, query=query, options=options)
            return parse(LeaderboardEntity, raw.data), raw.meta

        return AsyncPaginator(params, fetch, _RULES)
