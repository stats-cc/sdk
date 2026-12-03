"""The `leaderboards` resource: ranked, standard, level, mode and playlist boards."""

from __future__ import annotations

from functools import cached_property

from typing_extensions import Unpack

from .._models import parse
from .._pagination import AsyncPaginator, PageRules, SyncPage, next_page_number
from .._resource import AsyncAPIResource, SyncAPIResource, async_with_response, with_response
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
from ..types.slugs import ModeSlug, PlaylistSlug

__all__ = [
    "AsyncLeaderboards",
    "AsyncLeaderboardsWithResponse",
    "LeaderboardPage",
    "Leaderboards",
    "LeaderboardsWithResponse",
]

LeaderboardPage = SyncPage[LeaderboardEntity, LeaderboardEntryEntity]
"""A page of a leaderboard. Iterate it to walk every entry across pages."""

_RULES: PageRules[LeaderboardEntity, LeaderboardEntryEntity] = PageRules(
    parse=lambda data: parse(LeaderboardEntity, data), items=lambda page: page.entries, next_query=next_page_number
)


class Leaderboards(SyncAPIResource):
    """Leaderboards. Need a key with the `leaderboards` scope.

    Each method returns a page. Iterate it to walk every entry across pages.
    """

    def get_ranked(
        self, *, options: RequestOptions | None = None, **params: Unpack[GetRankedLeaderboardParams]
    ) -> LeaderboardPage:
        """`GET /v2/leaderboards/ranked`: the ranked board for a stat, platform and season."""
        return self._page("/v2/leaderboards/ranked", params, _RULES, options)

    def get_standard(
        self, *, options: RequestOptions | None = None, **params: Unpack[GetStandardLeaderboardParams]
    ) -> LeaderboardPage:
        """`GET /v2/leaderboards/standard`: the standard board for a stat, platform and season."""
        return self._page("/v2/leaderboards/standard", params, _RULES, options)

    def get_level(
        self, *, options: RequestOptions | None = None, **params: Unpack[GetLevelLeaderboardParams]
    ) -> LeaderboardPage:
        """`GET /v2/leaderboards/level`: profiles by level on a platform, across every season."""
        return self._page("/v2/leaderboards/level", params, _RULES, options)

    def get_mode(
        self, mode: ModeSlug | str, *, options: RequestOptions | None = None, **params: Unpack[GetModeLeaderboardParams]
    ) -> LeaderboardPage:
        """`GET /v2/leaderboards/modes/{mode}`: a mode's board for a stat, platform and season."""
        return self._page(f"/v2/leaderboards/modes/{segment(mode)}", params, _RULES, options)

    def get_playlist(
        self,
        playlist: PlaylistSlug | str,
        *,
        options: RequestOptions | None = None,
        **params: Unpack[GetPlaylistLeaderboardParams],
    ) -> LeaderboardPage:
        """`GET /v2/leaderboards/playlists/{playlist}`: a playlist's board for a stat, platform, region and season."""
        return self._page(f"/v2/leaderboards/playlists/{segment(playlist)}", params, _RULES, options)

    @cached_property
    def with_response(self) -> LeaderboardsWithResponse:
        """The same methods, returning the first page together with the response's metadata."""
        return LeaderboardsWithResponse(self)


class AsyncLeaderboards(AsyncAPIResource):
    """Leaderboards. Need a key with the `leaderboards` scope.

    `await` a method for a page, or `async for` over it to walk every entry across pages.
    """

    def get_ranked(
        self, *, options: RequestOptions | None = None, **params: Unpack[GetRankedLeaderboardParams]
    ) -> AsyncPaginator[LeaderboardEntity, LeaderboardEntryEntity]:
        """`GET /v2/leaderboards/ranked`: the ranked board for a stat, platform and season."""
        return self._paginator("/v2/leaderboards/ranked", params, _RULES, options)

    def get_standard(
        self, *, options: RequestOptions | None = None, **params: Unpack[GetStandardLeaderboardParams]
    ) -> AsyncPaginator[LeaderboardEntity, LeaderboardEntryEntity]:
        """`GET /v2/leaderboards/standard`: the standard board for a stat, platform and season."""
        return self._paginator("/v2/leaderboards/standard", params, _RULES, options)

    def get_level(
        self, *, options: RequestOptions | None = None, **params: Unpack[GetLevelLeaderboardParams]
    ) -> AsyncPaginator[LeaderboardEntity, LeaderboardEntryEntity]:
        """`GET /v2/leaderboards/level`: profiles by level on a platform, across every season."""
        return self._paginator("/v2/leaderboards/level", params, _RULES, options)

    def get_mode(
        self, mode: ModeSlug | str, *, options: RequestOptions | None = None, **params: Unpack[GetModeLeaderboardParams]
    ) -> AsyncPaginator[LeaderboardEntity, LeaderboardEntryEntity]:
        """`GET /v2/leaderboards/modes/{mode}`: a mode's board for a stat, platform and season."""
        return self._paginator(f"/v2/leaderboards/modes/{segment(mode)}", params, _RULES, options)

    def get_playlist(
        self,
        playlist: PlaylistSlug | str,
        *,
        options: RequestOptions | None = None,
        **params: Unpack[GetPlaylistLeaderboardParams],
    ) -> AsyncPaginator[LeaderboardEntity, LeaderboardEntryEntity]:
        """`GET /v2/leaderboards/playlists/{playlist}`: a playlist's board for a stat, platform, region and season."""
        return self._paginator(f"/v2/leaderboards/playlists/{segment(playlist)}", params, _RULES, options)

    @cached_property
    def with_response(self) -> AsyncLeaderboardsWithResponse:
        """The same methods, returning the first page together with the response's metadata."""
        return AsyncLeaderboardsWithResponse(self)


class LeaderboardsWithResponse:
    """`Leaderboards` methods that return an `APIResponse`."""

    def __init__(self, leaderboards: Leaderboards) -> None:
        self.get_ranked = with_response(leaderboards.get_ranked)
        self.get_standard = with_response(leaderboards.get_standard)
        self.get_level = with_response(leaderboards.get_level)
        self.get_mode = with_response(leaderboards.get_mode)
        self.get_playlist = with_response(leaderboards.get_playlist)


class AsyncLeaderboardsWithResponse:
    """`AsyncLeaderboards` methods that return an `APIResponse`."""

    def __init__(self, leaderboards: AsyncLeaderboards) -> None:
        self.get_ranked = async_with_response(leaderboards.get_ranked)
        self.get_standard = async_with_response(leaderboards.get_standard)
        self.get_level = async_with_response(leaderboards.get_level)
        self.get_mode = async_with_response(leaderboards.get_mode)
        self.get_playlist = async_with_response(leaderboards.get_playlist)
