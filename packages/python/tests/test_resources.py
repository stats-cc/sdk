"""One case per operation in the document: the request each method sends and the model it returns."""

from __future__ import annotations

import inspect
import logging
from collections.abc import Callable
from dataclasses import dataclass, field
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
    StatsEntity,
    WebhookProfilesAddedEntity,
    WebhookProfilesRemovedEntity,
    Wrapped,
    WrappedCommunity,
    WrappedPlatformsEntity,
)

from .document import document, example_body
from .helpers import FakeAPI, body_of, json_response

PROFILE = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92"
MATCH = "7d1faf77-1b21-4ad3-b6df-3368e087a9f4"
ITEM = "0193a1f2-0000-7000-8000-00000000000a"
WEBHOOK = "wh_01jcq7w8zk5m3n4p6r8t0v2x4z"


@dataclass
class Case:
    operation: str
    call: Callable[[Any], Any]
    method: str
    path: str
    query: list[tuple[str, str]] = field(default_factory=list[tuple[str, str]])
    headers: dict[str, str] = field(default_factory=dict[str, str])
    body: object = None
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
        lambda c: c.profiles.get_by_username("pc", "Some Name/1"),
        "GET",
        "/v2/profiles/pc/Some%20Name%2F1",
        returns=FullProfileEntity,
    ),
    Case(
        "get_profile_by_vanity",
        lambda c: c.profiles.get_by_vanity("nordwind"),
        "GET",
        "/v2/profiles/vanity/nordwind",
        returns=FullProfileEntity,
    ),
    Case(
        "search_profiles",
        lambda c: c.profiles.search(username="nordwind", platform="pc", limit=5),
        "GET",
        "/v2/profiles/search",
        query=[("username", "nordwind"), ("platform", "pc"), ("limit", "5")],
        returns=list,
    ),
    Case(
        "batch_profiles",
        lambda c: c.profiles.batch(profile_ids=[PROFILE]),
        "POST",
        "/v2/profiles/batch",
        body={"profile_ids": [PROFILE]},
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
    ),
    Case(
        "get_profile_encounters",
        lambda c: c.profiles.list_encounters(PROFILE, type="enemy"),
        "GET",
        f"/v2/profiles/{PROFILE}/encounters",
        query=[("type", "enemy")],
        returns=list,
    ),
    Case(
        "get_profile_maps",
        lambda c: c.profiles.list_maps(PROFILE),
        "GET",
        f"/v2/profiles/{PROFILE}/maps",
        returns=list,
    ),
    Case(
        "get_profile_operators",
        lambda c: c.profiles.list_operators(PROFILE, map="club-house"),
        "GET",
        f"/v2/profiles/{PROFILE}/operators",
        query=[("map", "club-house")],
        returns=list,
    ),
    Case(
        "get_profile_datacenters",
        lambda c: c.profiles.list_datacenters(PROFILE),
        "GET",
        f"/v2/profiles/{PROFILE}/datacenters",
        returns=list,
    ),
    Case(
        "get_profile_sessions",
        lambda c: c.profiles.list_sessions(PROFILE, playlist="ranked-solo"),
        "GET",
        f"/v2/profiles/{PROFILE}/sessions",
        query=[("playlist", "ranked-solo")],
        returns=list,
    ),
    Case(
        "get_profile_wrapped",
        lambda c: c.profiles.get_wrapped(PROFILE),
        "GET",
        f"/v2/profiles/{PROFILE}/wrapped",
        returns=Wrapped,
    ),
    Case(
        "get_profile_wrapped_platforms",
        lambda c: c.profiles.list_wrapped_platforms(PROFILE),
        "GET",
        f"/v2/profiles/{PROFILE}/wrapped/platforms",
        returns=WrappedPlatformsEntity,
    ),
    Case(
        "update_profile",
        lambda c: c.profiles.request_update(PROFILE),
        "POST",
        f"/v2/profiles/{PROFILE}/update",
        returns=type(None),
    ),
    Case("get_match", lambda c: c.matches.get(MATCH), "GET", f"/v2/matches/{MATCH}", returns=MatchDetailsEntity),
    Case(
        "batch_matches",
        lambda c: c.matches.batch(match_ids=(MATCH,)),
        "POST",
        "/v2/matches/batch",
        body={"match_ids": [MATCH]},
        returns=list,
    ),
    Case(
        "get_recent_matches",
        lambda c: c.matches.list_recent(),
        "GET",
        "/v2/matches/recent",
        returns=list,
    ),
    Case(
        "get_ranked_leaderboard",
        lambda c: c.leaderboards.get_ranked(stat="rp", platform="pc", page=2),
        "GET",
        "/v2/leaderboards/ranked",
        query=[("stat", "rp"), ("platform", "pc"), ("page", "2")],
    ),
    Case(
        "get_level_leaderboard",
        lambda c: c.leaderboards.get_level(platform="console"),
        "GET",
        "/v2/leaderboards/level",
        query=[("platform", "console")],
    ),
    Case(
        "get_mode_leaderboard",
        lambda c: c.leaderboards.get_mode("ranked-bomb", stat="kd", platform="pc", season="system-override"),
        "GET",
        "/v2/leaderboards/modes/ranked-bomb",
        query=[("stat", "kd"), ("platform", "pc"), ("season", "system-override")],
    ),
    Case(
        "get_playlist_leaderboard",
        lambda c: c.leaderboards.get_playlist("ranked", stat="rp", platform="pc", region="emea"),
        "GET",
        "/v2/leaderboards/playlists/ranked",
        query=[("stat", "rp"), ("platform", "pc"), ("region", "emea")],
    ),
    Case(
        "get_rank_distribution",
        lambda c: c.distributions.get_ranks(season="system-override", platform="pc", playlist="ranked-solo"),
        "GET",
        "/v2/distributions/ranks",
        query=[("season", "system-override"), ("platform", "pc"), ("playlist", "ranked-solo")],
        returns=RankDistributionEntity,
    ),
    Case(
        "get_community_wrapped",
        lambda c: c.distributions.get_wrapped(),
        "GET",
        "/v2/distributions/wrapped",
        returns=WrappedCommunity,
    ),
    Case("get_stats", lambda c: c.stats.get(), "GET", "/v2/stats", returns=StatsEntity),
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
    ),
    Case("get_item", lambda c: c.items.get(ITEM), "GET", f"/v2/items/{ITEM}", returns=ItemEntity),
    Case("list_webhooks", lambda c: c.webhooks.list(), "GET", "/v2/webhooks", returns=list),
    Case(
        "list_webhook_profiles",
        lambda c: c.webhooks.profiles.list(WEBHOOK, cursor="abc"),
        "GET",
        f"/v2/webhooks/{WEBHOOK}/profiles",
        query=[("cursor", "abc")],
    ),
    Case(
        "add_webhook_profiles",
        lambda c: c.webhooks.profiles.add(WEBHOOK, profile_ids=[PROFILE]),
        "PUT",
        f"/v2/webhooks/{WEBHOOK}/profiles",
        body={"profile_ids": [PROFILE]},
        returns=WebhookProfilesAddedEntity,
    ),
    Case(
        "remove_webhook_profiles",
        lambda c: c.webhooks.profiles.remove(WEBHOOK, profile_ids=[PROFILE]),
        "DELETE",
        f"/v2/webhooks/{WEBHOOK}/profiles",
        body={"profile_ids": [PROFILE]},
        returns=WebhookProfilesRemovedEntity,
    ),
]


def respond(case: Case) -> Callable[[httpx.Request], httpx.Response]:
    """Answer with the operation's documented response."""
    body = example_body(case.operation)

    def answer(_: httpx.Request) -> httpx.Response:
        return httpx.Response(204) if body is None else json_response(body)

    return answer


def check_request(api: FakeAPI, case: Case) -> None:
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
    operations = sorted(spec["operationId"] for item in document()["paths"].values() for spec in item.values())
    assert sorted(case.operation for case in CASES) == operations


def test_sync_and_async_clients_have_the_same_surface() -> None:
    sync, other = StatsCC(None), AsyncStatsCC(None)

    names = ("config", "profiles", "matches", "leaderboards", "distributions", "bans", "items", "stats", "webhooks")

    for name in names:
        sync_methods = {m for m in dir(getattr(sync, name)) if not m.startswith("_")}
        async_methods = {m for m in dir(getattr(other, name)) if not m.startswith("_")}
        assert sync_methods == async_methods, name

    assert {m for m in dir(sync.webhooks.profiles) if not m.startswith("_")} == {
        m for m in dir(other.webhooks.profiles) if not m.startswith("_")
    }


@pytest.mark.parametrize("case", CASES, ids=lambda case: case.operation)
def test_sync(case: Case, caplog: pytest.LogCaptureFixture) -> None:
    api = FakeAPI(respond(case))
    with caplog.at_level(logging.DEBUG, logger="statscc"):
        result = case.call(api.client())
    check_request(api, case)
    assert not caplog.records, "the documented response does not validate against its model"
    if case.returns is None:
        assert isinstance(result, SyncPage)
    else:
        assert isinstance(result, case.returns)


@pytest.mark.parametrize("case", CASES, ids=lambda case: case.operation)
async def test_async(case: Case) -> None:
    api = FakeAPI(respond(case))
    result = await case.call(api.async_client())
    check_request(api, case)
    if case.returns is None:
        assert isinstance(result, AsyncPage)
    else:
        assert isinstance(result, case.returns)


def test_async_methods_that_make_requests_are_coroutines_or_paginators() -> None:
    client = AsyncStatsCC(None)
    assert inspect.iscoroutinefunction(client.profiles.get)
    assert not inspect.iscoroutinefunction(client.profiles.list_matches)


def test_leaves_out_the_locale_header_when_none_is_given() -> None:
    api = FakeAPI(lambda _: json_response({}))
    api.client().config.get()
    assert "x-locale" not in api.last.headers


def test_decodes_the_documented_response_into_typed_models() -> None:
    api = FakeAPI(lambda _: json_response(example_body("search_items")))
    page = api.client().items.search()
    assert page.data.pagination.page == 1
    assert page.items[0].model_extra == {}
