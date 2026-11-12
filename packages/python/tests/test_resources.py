from __future__ import annotations

import inspect
import json
from collections.abc import Callable
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

import httpx
import pytest

from statscc import AsyncPage, AsyncStatsCC, StatsCC, SyncPage
from statscc.types import (
    BanTimelineEntity,
    ConfigEntity,
    ConfigObjectsEntity,
    FullProfileEntity,
    ItemEntity,
    MatchDetailsEntity,
    ProfileSummaryEntity,
    RankDistributionEntity,
    WebhookProfilesAdded,
    WebhookProfilesRemoved,
)

from .helpers import MockAPI, body_of, json_response

PROFILE = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92"
MATCH = "7d1faf77-1b21-4ad3-b6df-3368e087a9f4"
ITEM = "0193a1f2-0000-7000-8000-00000000000a"
WEBHOOK = "0193a1f2-0000-7000-8000-000000000001"
DOCUMENT = Path(__file__).resolve().parents[3] / "openapi" / "siege.json"

PAGINATION = {"page": 1, "per_page": 100, "total_items": 1, "total_pages": 1}
LEADERBOARD = {
    "stat": "rp",
    "entries": [],
    "last_updated": "2026-11-12T20:00:00Z",
    "max_entries": 9999,
    "pagination": PAGINATION,
}


@dataclass
class Case:
    operation: str
    call: Callable[[Any], Any]
    method: str
    path: str
    query: list[tuple[str, str]] = field(default_factory=list)
    headers: dict[str, str] = field(default_factory=dict)
    body: object = None
    answer: object = field(default_factory=dict)
    returns: type | None = None


CASES = [
    Case(
        "get_config",
        lambda c: c.config.get(locale="fr"),
        "GET",
        "/v2/config",
        headers={"x-locale": "fr"},
        returns=ConfigEntity,
    ),
    Case("get_config_objects", lambda c: c.config.objects(), "GET", "/v2/config/objects", returns=ConfigObjectsEntity),
    Case(
        "get_profile",
        lambda c: c.profiles.get(PROFILE, increment_views=False),
        "GET",
        f"/v2/profiles/{PROFILE}",
        query=[("increment_views", "false")],
        returns=FullProfileEntity,
    ),
    Case(
        "get_profile_by_username",
        lambda c: c.profiles.get_by_username("ubi", "Some Name/1"),
        "GET",
        "/v2/profiles/ubi/Some%20Name%2F1",
        returns=FullProfileEntity,
    ),
    Case(
        "get_profile_by_vanity",
        lambda c: c.profiles.get_by_vanity("beaulo"),
        "GET",
        "/v2/profiles/vanity/beaulo",
        returns=FullProfileEntity,
    ),
    Case(
        "search_profiles",
        lambda c: c.profiles.search(username="beaulo", platform="ubi", limit=5),
        "GET",
        "/v2/profiles/search",
        query=[("username", "beaulo"), ("platform", "ubi"), ("limit", "5")],
        answer=[],
        returns=list,
    ),
    Case(
        "batch_profiles",
        lambda c: c.profiles.batch(profile_ids=[PROFILE]),
        "POST",
        "/v2/profiles/batch",
        body={"profile_ids": [PROFILE]},
        answer=[],
        returns=list,
    ),
    Case(
        "get_profile_summary",
        lambda c: c.profiles.get_summary(PROFILE, playlist="ranked"),
        "GET",
        f"/v2/profiles/{PROFILE}/summary",
        query=[("playlist", "ranked")],
        returns=ProfileSummaryEntity,
    ),
    Case(
        "get_profile_matches",
        lambda c: c.profiles.list_matches(PROFILE, season="system-override", limit=5),
        "GET",
        f"/v2/profiles/{PROFILE}/matches",
        query=[("season", "system-override"), ("limit", "5")],
        answer=[],
    ),
    Case(
        "get_profile_encounters",
        lambda c: c.profiles.list_encounters(PROFILE, type="enemy"),
        "GET",
        f"/v2/profiles/{PROFILE}/encounters",
        query=[("type", "enemy")],
        answer=[],
        returns=list,
    ),
    Case(
        "get_profile_maps",
        lambda c: c.profiles.list_maps(PROFILE),
        "GET",
        f"/v2/profiles/{PROFILE}/maps",
        answer=[],
        returns=list,
    ),
    Case(
        "get_profile_operators",
        lambda c: c.profiles.list_operators(PROFILE, map="club-house"),
        "GET",
        f"/v2/profiles/{PROFILE}/operators",
        query=[("map", "club-house")],
        answer=[],
        returns=list,
    ),
    Case(
        "get_profile_datacenters",
        lambda c: c.profiles.list_datacenters(PROFILE),
        "GET",
        f"/v2/profiles/{PROFILE}/datacenters",
        answer=[],
        returns=list,
    ),
    Case(
        "get_profile_sessions",
        lambda c: c.profiles.list_sessions(PROFILE),
        "GET",
        f"/v2/profiles/{PROFILE}/sessions",
        answer=[],
        returns=list,
    ),
    Case(
        "update_profile",
        lambda c: c.profiles.request_update(PROFILE),
        "POST",
        f"/v2/profiles/{PROFILE}/update",
        answer=None,
        returns=type(None),
    ),
    Case("get_match", lambda c: c.matches.get(MATCH), "GET", f"/v2/matches/{MATCH}", returns=MatchDetailsEntity),
    Case(
        "batch_matches",
        lambda c: c.matches.batch(match_ids=(MATCH,)),
        "POST",
        "/v2/matches/batch",
        body={"match_ids": [MATCH]},
        answer=[],
        returns=list,
    ),
    Case(
        "get_recent_matches",
        lambda c: c.matches.list_recent(),
        "GET",
        "/v2/matches/recent",
        answer=[],
        returns=list,
    ),
    Case(
        "get_ranked_leaderboard",
        lambda c: c.leaderboards.get_ranked(stat="rp", platform="pc", page=2),
        "GET",
        "/v2/leaderboards/ranked",
        query=[("stat", "rp"), ("platform", "pc"), ("page", "2")],
        answer=LEADERBOARD,
    ),
    Case(
        "get_standard_leaderboard",
        lambda c: c.leaderboards.get_standard(stat="wins", platform="all"),
        "GET",
        "/v2/leaderboards/standard",
        query=[("stat", "wins"), ("platform", "all")],
        answer=LEADERBOARD,
    ),
    Case(
        "get_level_leaderboard",
        lambda c: c.leaderboards.get_level(platform="console"),
        "GET",
        "/v2/leaderboards/level",
        query=[("platform", "console")],
        answer=LEADERBOARD,
    ),
    Case(
        "get_mode_leaderboard",
        lambda c: c.leaderboards.get_mode("ranked-bomb", stat="kd", platform="pc", season="system-override"),
        "GET",
        "/v2/leaderboards/modes/ranked-bomb",
        query=[("stat", "kd"), ("platform", "pc"), ("season", "system-override")],
        answer=LEADERBOARD,
    ),
    Case(
        "get_playlist_leaderboard",
        lambda c: c.leaderboards.get_playlist("ranked", stat="rp", platform="pc", region="emea"),
        "GET",
        "/v2/leaderboards/playlists/ranked",
        query=[("stat", "rp"), ("platform", "pc"), ("region", "emea")],
        answer=LEADERBOARD,
    ),
    Case(
        "get_rank_distribution",
        lambda c: c.distributions.get_ranks(season="system-override", platform="pc"),
        "GET",
        "/v2/distributions/ranks",
        query=[("season", "system-override"), ("platform", "pc")],
        returns=RankDistributionEntity,
    ),
    Case(
        "get_ban_timeline",
        lambda c: c.bans.get_timeline(interval="day"),
        "GET",
        "/v2/bans/timeline",
        query=[("interval", "day")],
        returns=BanTimelineEntity,
    ),
    Case(
        "search_items",
        lambda c: c.items.search(name="black ice", tags=["Y8S3,Y8S4", "rarity_legendary"], direction="desc"),
        "GET",
        "/v2/items",
        query=[("name", "black ice"), ("tags", "Y8S3,Y8S4"), ("tags", "rarity_legendary"), ("direction", "desc")],
        answer={"items": [], "pagination": PAGINATION},
    ),
    Case("get_item", lambda c: c.items.get(ITEM), "GET", f"/v2/items/{ITEM}", returns=ItemEntity),
]

# Routes of SPEC.md §8.7 the document does not carry yet.
SPEC_CASES = [
    Case("list_webhooks", lambda c: c.webhooks.list(), "GET", "/v2/webhooks", answer=[], returns=list),
    Case(
        "list_webhook_profiles",
        lambda c: c.webhooks.profiles.list(WEBHOOK, cursor="abc"),
        "GET",
        f"/v2/webhooks/{WEBHOOK}/profiles",
        query=[("cursor", "abc")],
        answer={"profiles": [], "next_cursor": None},
    ),
    Case(
        "add_webhook_profiles",
        lambda c: c.webhooks.profiles.add(WEBHOOK, profile_ids=[PROFILE]),
        "PUT",
        f"/v2/webhooks/{WEBHOOK}/profiles",
        body={"profile_ids": [PROFILE]},
        answer={"added": 1, "already_subscribed": 0},
        returns=WebhookProfilesAdded,
    ),
    Case(
        "remove_webhook_profiles",
        lambda c: c.webhooks.profiles.remove(WEBHOOK, profile_ids=[PROFILE]),
        "DELETE",
        f"/v2/webhooks/{WEBHOOK}/profiles",
        body={"profile_ids": [PROFILE]},
        answer={"removed": 1},
        returns=WebhookProfilesRemoved,
    ),
]


def respond(case: Case) -> Callable[[httpx.Request], httpx.Response]:
    def answer(_: httpx.Request) -> httpx.Response:
        return httpx.Response(204) if case.answer is None else json_response(case.answer)

    return answer


def check_request(api: MockAPI, case: Case) -> None:
    assert len(api.requests) == 1
    request = api.last
    assert request.method == case.method
    assert f"{request.url.scheme}://{request.url.host}{request.url.raw_path.split(b'?')[0].decode()}" == (
        f"https://api.stats.cc/siege{case.path}"
    )
    assert request.url.params.multi_items() == case.query
    assert request.headers["x-api-key"] == "scc_test"
    assert body_of(request) == case.body
    assert request.headers.get("content-type") == (None if case.body is None else "application/json")
    for name, value in case.headers.items():
        assert request.headers[name] == value


def test_every_operation_in_the_document_has_a_method() -> None:
    document = json.loads(DOCUMENT.read_text(encoding="utf-8"))
    operations = sorted(operation["operationId"] for item in document["paths"].values() for operation in item.values())
    assert sorted(case.operation for case in CASES) == operations


def test_sync_and_async_clients_have_the_same_surface() -> None:
    sync, other = StatsCC(api_key=None), AsyncStatsCC(api_key=None)
    for name in ("config", "profiles", "matches", "leaderboards", "distributions", "bans", "items", "webhooks"):
        sync_methods = {m for m in dir(getattr(sync, name)) if not m.startswith("_")}
        async_methods = {m for m in dir(getattr(other, name)) if not m.startswith("_")}
        assert sync_methods == async_methods, name
    assert {m for m in dir(sync.webhooks.profiles) if not m.startswith("_")} == {
        m for m in dir(other.webhooks.profiles) if not m.startswith("_")
    }


@pytest.mark.parametrize("case", CASES + SPEC_CASES, ids=lambda case: case.operation)
def test_sync(case: Case) -> None:
    api = MockAPI(respond(case))
    result = case.call(api.client())
    check_request(api, case)
    if case.returns is None:
        assert isinstance(result, SyncPage)
    else:
        assert isinstance(result, case.returns)


@pytest.mark.parametrize("case", CASES + SPEC_CASES, ids=lambda case: case.operation)
async def test_async(case: Case) -> None:
    api = MockAPI(respond(case))
    result = await case.call(api.async_client())
    check_request(api, case)
    if case.returns is None:
        assert isinstance(result, AsyncPage)
    else:
        assert isinstance(result, case.returns)


def test_async_methods_that_make_requests_are_coroutines_or_paginators() -> None:
    client = AsyncStatsCC(api_key=None)
    assert inspect.iscoroutinefunction(client.profiles.get)
    assert not inspect.iscoroutinefunction(client.profiles.list_matches)


def test_leaves_out_the_locale_header_when_none_is_given() -> None:
    api = MockAPI(lambda _: json_response({}))
    api.client().config.get()
    assert "x-locale" not in api.last.headers


def test_returns_typed_models_from_a_valid_body() -> None:
    api = MockAPI(lambda _: json_response({"items": [], "pagination": PAGINATION}))
    page = api.client().items.search()
    assert page.data.pagination.total_pages == 1
    assert page.items == []
