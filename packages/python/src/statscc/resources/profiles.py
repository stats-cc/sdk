from __future__ import annotations

from functools import cached_property

from typing_extensions import Unpack

from .._models import parse, parse_list
from .._pagination import AsyncPaginator, PageRules, Query, SyncPage
from .._resource import AsyncAPIResource, SyncAPIResource, async_with_response, with_response
from .._response import ResponseMeta
from .._transport import segment
from .._types import RequestOptions
from ..types.params import (
    BatchProfilesParams,
    GetProfileByUsernameParams,
    GetProfileByVanityParams,
    GetProfileDatacentersParams,
    GetProfileEncountersParams,
    GetProfileMapsParams,
    GetProfileMatchesParams,
    GetProfileOperatorsParams,
    GetProfileParams,
    GetProfileSummaryParams,
    SearchProfilesParams,
)
from ..types.siege import (
    DatacenterRecordEntity,
    EncounteredProfileEntity,
    FullProfileEntity,
    ProfileMapStatsEntity,
    ProfileMatchEntity,
    ProfileOperatorStatsEntity,
    ProfileSummaryEntity,
    RankedSeasonSessionEntity,
    SearchProfileEntity,
)

__all__ = ["AsyncProfiles", "AsyncProfilesWithResponse", "MatchHistoryPage", "Profiles", "ProfilesWithResponse"]

DEFAULT_MATCHES_LIMIT = 20
"""Matches the API returns per page when `limit` is not set."""

MatchHistoryPage = SyncPage[list[ProfileMatchEntity], ProfileMatchEntity]
"""A page of match history. Iterate it to walk back through every match."""


def _next_matches(page: list[ProfileMatchEntity], query: Query) -> Query | None:
    """Pass the last match's id as `before`, until a page comes back shorter than `limit`."""
    limit = query.get("limit")
    if not page or len(page) < (limit if isinstance(limit, int) else DEFAULT_MATCHES_LIMIT):
        return None
    return {**query, "before": page[-1].id}


_MATCH_RULES: PageRules[list[ProfileMatchEntity], ProfileMatchEntity] = PageRules(
    items=lambda page: page, next_query=_next_matches
)


class Profiles(SyncAPIResource):
    """Profiles: lookups, search, and each profile's stats and history. Needs the `profiles` scope."""

    def get(
        self, profile_id: str, *, options: RequestOptions | None = None, **params: Unpack[GetProfileParams]
    ) -> FullProfileEntity:
        """`GET /v2/profiles/{profile_id}`: the full profile."""
        raw = self._request("GET", f"/v2/profiles/{segment(profile_id)}", query=params, options=options)
        return parse(FullProfileEntity, raw.data)

    def get_by_username(
        self,
        platform: str,
        username: str,
        *,
        options: RequestOptions | None = None,
        **params: Unpack[GetProfileByUsernameParams],
    ) -> FullProfileEntity:
        """`GET /v2/profiles/{platform_slug}/{username}`: the full profile by its current username on a platform.

        `platform` is a slug from `platforms` in `GET /v2/config`: `pc`, `xbox` or `playstation`.
        """
        path = f"/v2/profiles/{segment(platform)}/{segment(username)}"
        raw = self._request("GET", path, query=params, options=options)
        return parse(FullProfileEntity, raw.data)

    def get_by_vanity(
        self, name: str, *, options: RequestOptions | None = None, **params: Unpack[GetProfileByVanityParams]
    ) -> FullProfileEntity:
        """`GET /v2/profiles/vanity/{name}`: the full profile by the vanity name its owner set."""
        raw = self._request("GET", f"/v2/profiles/vanity/{segment(name)}", query=params, options=options)
        return parse(FullProfileEntity, raw.data)

    def search(
        self, *, options: RequestOptions | None = None, **params: Unpack[SearchProfilesParams]
    ) -> list[SearchProfileEntity]:
        """`GET /v2/profiles/search`: profiles whose username or a past alias matches."""
        raw = self._request("GET", "/v2/profiles/search", query=params, options=options)
        return parse_list(SearchProfileEntity, raw.data)

    def batch(
        self, *, options: RequestOptions | None = None, **body: Unpack[BatchProfilesParams]
    ) -> list[FullProfileEntity]:
        """`POST /v2/profiles/batch`: full profiles for up to 10 ids. Counts once per id against the quota."""
        raw = self._request("POST", "/v2/profiles/batch", body=_body(body), options=options)
        return parse_list(FullProfileEntity, raw.data)

    def get_summary(
        self, profile_id: str, *, options: RequestOptions | None = None, **params: Unpack[GetProfileSummaryParams]
    ) -> ProfileSummaryEntity:
        """`GET /v2/profiles/{profile_id}/summary`: totals over a time window."""
        raw = self._request("GET", f"/v2/profiles/{segment(profile_id)}/summary", query=params, options=options)
        return parse(ProfileSummaryEntity, raw.data)

    def list_matches(
        self, profile_id: str, *, options: RequestOptions | None = None, **params: Unpack[GetProfileMatchesParams]
    ) -> MatchHistoryPage:
        """`GET /v2/profiles/{profile_id}/matches`: match history, most recent first. Needs `matches` too.

        Returns one page. Iterating it walks back through history, passing the last match's id as `before`, until a
        page comes back short.
        """
        path = f"/v2/profiles/{segment(profile_id)}/matches"

        def fetch(query: Query) -> tuple[list[ProfileMatchEntity], ResponseMeta]:
            raw = self._request("GET", path, query=query, options=options)
            return parse_list(ProfileMatchEntity, raw.data), raw.meta

        data, response = fetch(params)
        return SyncPage(data, response, params, fetch, _MATCH_RULES)

    def list_encounters(
        self, profile_id: str, *, options: RequestOptions | None = None, **params: Unpack[GetProfileEncountersParams]
    ) -> list[EncounteredProfileEntity]:
        """`GET /v2/profiles/{profile_id}/encounters`: profiles seen as teammates or opponents. Needs `matches` too."""
        raw = self._request("GET", f"/v2/profiles/{segment(profile_id)}/encounters", query=params, options=options)
        return parse_list(EncounteredProfileEntity, raw.data)

    def list_maps(
        self, profile_id: str, *, options: RequestOptions | None = None, **params: Unpack[GetProfileMapsParams]
    ) -> list[ProfileMapStatsEntity]:
        """`GET /v2/profiles/{profile_id}/maps`: the record on each map."""
        raw = self._request("GET", f"/v2/profiles/{segment(profile_id)}/maps", query=params, options=options)
        return parse_list(ProfileMapStatsEntity, raw.data)

    def list_operators(
        self, profile_id: str, *, options: RequestOptions | None = None, **params: Unpack[GetProfileOperatorsParams]
    ) -> list[ProfileOperatorStatsEntity]:
        """`GET /v2/profiles/{profile_id}/operators`: the record on each operator."""
        raw = self._request("GET", f"/v2/profiles/{segment(profile_id)}/operators", query=params, options=options)
        return parse_list(ProfileOperatorStatsEntity, raw.data)

    def list_datacenters(
        self, profile_id: str, *, options: RequestOptions | None = None, **params: Unpack[GetProfileDatacentersParams]
    ) -> list[DatacenterRecordEntity]:
        """`GET /v2/profiles/{profile_id}/datacenters`: matches played per datacenter in a season."""
        raw = self._request("GET", f"/v2/profiles/{segment(profile_id)}/datacenters", query=params, options=options)
        return parse_list(DatacenterRecordEntity, raw.data)

    def list_sessions(
        self, profile_id: str, *, options: RequestOptions | None = None
    ) -> list[RankedSeasonSessionEntity]:
        """`GET /v2/profiles/{profile_id}/sessions`: this season's ranked play grouped into sessions."""
        raw = self._request("GET", f"/v2/profiles/{segment(profile_id)}/sessions", options=options)
        return parse_list(RankedSeasonSessionEntity, raw.data)

    def request_update(self, profile_id: str, *, options: RequestOptions | None = None) -> None:
        """`POST /v2/profiles/{profile_id}/update`: queue a fresh fetch from Ubisoft and a recompute.

        Returns once queued, not once done. Needs the `profiles:update` scope, and raises `ConflictError` inside the
        profile's cooldown.
        """
        self._request("POST", f"/v2/profiles/{segment(profile_id)}/update", options=options)

    @cached_property
    def with_response(self) -> ProfilesWithResponse:
        """The same methods, returning the body together with the response's metadata. Pages carry `response`."""
        return ProfilesWithResponse(self)


class AsyncProfiles(AsyncAPIResource):
    """Profiles: lookups, search, and each profile's stats and history. Needs the `profiles` scope."""

    async def get(
        self, profile_id: str, *, options: RequestOptions | None = None, **params: Unpack[GetProfileParams]
    ) -> FullProfileEntity:
        """`GET /v2/profiles/{profile_id}`: the full profile."""
        raw = await self._request("GET", f"/v2/profiles/{segment(profile_id)}", query=params, options=options)
        return parse(FullProfileEntity, raw.data)

    async def get_by_username(
        self,
        platform: str,
        username: str,
        *,
        options: RequestOptions | None = None,
        **params: Unpack[GetProfileByUsernameParams],
    ) -> FullProfileEntity:
        """`GET /v2/profiles/{platform_slug}/{username}`: the full profile by its current username on a platform.

        `platform` is a slug from `platforms` in `GET /v2/config`: `pc`, `xbox` or `playstation`.
        """
        path = f"/v2/profiles/{segment(platform)}/{segment(username)}"
        raw = await self._request("GET", path, query=params, options=options)
        return parse(FullProfileEntity, raw.data)

    async def get_by_vanity(
        self, name: str, *, options: RequestOptions | None = None, **params: Unpack[GetProfileByVanityParams]
    ) -> FullProfileEntity:
        """`GET /v2/profiles/vanity/{name}`: the full profile by the vanity name its owner set."""
        raw = await self._request("GET", f"/v2/profiles/vanity/{segment(name)}", query=params, options=options)
        return parse(FullProfileEntity, raw.data)

    async def search(
        self, *, options: RequestOptions | None = None, **params: Unpack[SearchProfilesParams]
    ) -> list[SearchProfileEntity]:
        """`GET /v2/profiles/search`: profiles whose username or a past alias matches."""
        raw = await self._request("GET", "/v2/profiles/search", query=params, options=options)
        return parse_list(SearchProfileEntity, raw.data)

    async def batch(
        self, *, options: RequestOptions | None = None, **body: Unpack[BatchProfilesParams]
    ) -> list[FullProfileEntity]:
        """`POST /v2/profiles/batch`: full profiles for up to 10 ids. Counts once per id against the quota."""
        raw = await self._request("POST", "/v2/profiles/batch", body=_body(body), options=options)
        return parse_list(FullProfileEntity, raw.data)

    async def get_summary(
        self, profile_id: str, *, options: RequestOptions | None = None, **params: Unpack[GetProfileSummaryParams]
    ) -> ProfileSummaryEntity:
        """`GET /v2/profiles/{profile_id}/summary`: totals over a time window."""
        path = f"/v2/profiles/{segment(profile_id)}/summary"
        raw = await self._request("GET", path, query=params, options=options)
        return parse(ProfileSummaryEntity, raw.data)

    def list_matches(
        self, profile_id: str, *, options: RequestOptions | None = None, **params: Unpack[GetProfileMatchesParams]
    ) -> AsyncPaginator[list[ProfileMatchEntity], ProfileMatchEntity]:
        """`GET /v2/profiles/{profile_id}/matches`: match history, most recent first. Needs `matches` too.

        `await` for one page, or `async for` to walk back through history, passing the last match's id as `before`,
        until a page comes back short.
        """
        path = f"/v2/profiles/{segment(profile_id)}/matches"

        async def fetch(query: Query) -> tuple[list[ProfileMatchEntity], ResponseMeta]:
            raw = await self._request("GET", path, query=query, options=options)
            return parse_list(ProfileMatchEntity, raw.data), raw.meta

        return AsyncPaginator(params, fetch, _MATCH_RULES)

    async def list_encounters(
        self, profile_id: str, *, options: RequestOptions | None = None, **params: Unpack[GetProfileEncountersParams]
    ) -> list[EncounteredProfileEntity]:
        """`GET /v2/profiles/{profile_id}/encounters`: profiles seen as teammates or opponents. Needs `matches` too."""
        path = f"/v2/profiles/{segment(profile_id)}/encounters"
        raw = await self._request("GET", path, query=params, options=options)
        return parse_list(EncounteredProfileEntity, raw.data)

    async def list_maps(
        self, profile_id: str, *, options: RequestOptions | None = None, **params: Unpack[GetProfileMapsParams]
    ) -> list[ProfileMapStatsEntity]:
        """`GET /v2/profiles/{profile_id}/maps`: the record on each map."""
        raw = await self._request("GET", f"/v2/profiles/{segment(profile_id)}/maps", query=params, options=options)
        return parse_list(ProfileMapStatsEntity, raw.data)

    async def list_operators(
        self, profile_id: str, *, options: RequestOptions | None = None, **params: Unpack[GetProfileOperatorsParams]
    ) -> list[ProfileOperatorStatsEntity]:
        """`GET /v2/profiles/{profile_id}/operators`: the record on each operator."""
        path = f"/v2/profiles/{segment(profile_id)}/operators"
        raw = await self._request("GET", path, query=params, options=options)
        return parse_list(ProfileOperatorStatsEntity, raw.data)

    async def list_datacenters(
        self, profile_id: str, *, options: RequestOptions | None = None, **params: Unpack[GetProfileDatacentersParams]
    ) -> list[DatacenterRecordEntity]:
        """`GET /v2/profiles/{profile_id}/datacenters`: matches played per datacenter in a season."""
        path = f"/v2/profiles/{segment(profile_id)}/datacenters"
        raw = await self._request("GET", path, query=params, options=options)
        return parse_list(DatacenterRecordEntity, raw.data)

    async def list_sessions(
        self, profile_id: str, *, options: RequestOptions | None = None
    ) -> list[RankedSeasonSessionEntity]:
        """`GET /v2/profiles/{profile_id}/sessions`: this season's ranked play grouped into sessions."""
        raw = await self._request("GET", f"/v2/profiles/{segment(profile_id)}/sessions", options=options)
        return parse_list(RankedSeasonSessionEntity, raw.data)

    async def request_update(self, profile_id: str, *, options: RequestOptions | None = None) -> None:
        """`POST /v2/profiles/{profile_id}/update`: queue a fresh fetch from Ubisoft and a recompute.

        Returns once queued, not once done. Needs the `profiles:update` scope, and raises `ConflictError` inside the
        profile's cooldown.
        """
        await self._request("POST", f"/v2/profiles/{segment(profile_id)}/update", options=options)

    @cached_property
    def with_response(self) -> AsyncProfilesWithResponse:
        """The same methods, returning the body together with the response's metadata. Pages carry `response`."""
        return AsyncProfilesWithResponse(self)


class ProfilesWithResponse:
    """`Profiles` methods that return an `APIResponse`."""

    def __init__(self, profiles: Profiles) -> None:
        self.get = with_response(profiles.get)
        self.get_by_username = with_response(profiles.get_by_username)
        self.get_by_vanity = with_response(profiles.get_by_vanity)
        self.search = with_response(profiles.search)
        self.batch = with_response(profiles.batch)
        self.get_summary = with_response(profiles.get_summary)
        self.list_encounters = with_response(profiles.list_encounters)
        self.list_maps = with_response(profiles.list_maps)
        self.list_operators = with_response(profiles.list_operators)
        self.list_datacenters = with_response(profiles.list_datacenters)
        self.list_sessions = with_response(profiles.list_sessions)
        self.request_update = with_response(profiles.request_update)


class AsyncProfilesWithResponse:
    """`AsyncProfiles` methods that return an `APIResponse`."""

    def __init__(self, profiles: AsyncProfiles) -> None:
        self.get = async_with_response(profiles.get)
        self.get_by_username = async_with_response(profiles.get_by_username)
        self.get_by_vanity = async_with_response(profiles.get_by_vanity)
        self.search = async_with_response(profiles.search)
        self.batch = async_with_response(profiles.batch)
        self.get_summary = async_with_response(profiles.get_summary)
        self.list_encounters = async_with_response(profiles.list_encounters)
        self.list_maps = async_with_response(profiles.list_maps)
        self.list_operators = async_with_response(profiles.list_operators)
        self.list_datacenters = async_with_response(profiles.list_datacenters)
        self.list_sessions = async_with_response(profiles.list_sessions)
        self.request_update = async_with_response(profiles.request_update)


def _body(body: BatchProfilesParams) -> dict[str, object]:
    return {"profile_ids": list(body["profile_ids"])}
