"""Typed slugs and the `SiegeConfig` lookups, against a config captured from the API.

The lines ignoring `arg-type` and `reportArgumentType` are the type test: each marks a call both checkers must refuse.
Both fail on an ignore that silences nothing, so this file stops passing the moment a wrong kind of slug type-checks.
"""

from __future__ import annotations

import json
from typing import Any, NewType, assert_type, get_args, get_origin, get_type_hints

import pytest

from statscc import ALL_PLATFORM_FAMILIES, AsyncStatsCC, SiegeConfig, StatsCC
from statscc.types import (
    ConfigEntity,
    MapSlug,
    PlatformFamilySlug,
    PlatformSlug,
    RankEntity,
    RankSlug,
    RankTierSlug,
    SeasonSlug,
    slugs,
    webhooks,
)

from .helpers import FIXTURES, FakeAPI, captured, json_response

MAPPING = json.loads((FIXTURES.parents[3] / "openapi" / "slugs.json").read_text(encoding="utf-8"))
PATH_PARAMETERS = {
    ("get_profile_by_username", "platform_slug"): ("profiles", "get_by_username", "platform"),
    ("get_mode_leaderboard", "mode"): ("leaderboards", "get_mode", "mode"),
    ("get_playlist_leaderboard", "playlist"): ("leaderboards", "get_playlist", "playlist"),
}
"""Each path parameter openapi/slugs.json lists, and the method argument that takes it."""

WEBHOOK_MODELS = {"match.ended": webhooks.MatchEndedEvent, "profile.updated": webhooks.ProfileUpdatedEvent}


@pytest.fixture
def config() -> SiegeConfig:
    body = captured("config").json()
    return SiegeConfig.from_entity(ConfigEntity.model_validate(body))


@pytest.mark.parametrize("kind", MAPPING["kinds"], ids=lambda kind: kind["kind"])
def test_each_lookup_finds_its_entries_by_slug_and_nothing_for_an_unknown_one(
    config: SiegeConfig, kind: dict[str, Any]
) -> None:
    lookup = getattr(config, kind["lookup"]["python"])
    slug_type = getattr(slugs, kind["type"]["python"])

    for slug in getattr(config.data, kind["collection"]):
        assert lookup(slug_type(slug)).slug == slug

    assert lookup(slug_type("not-a-slug")) is None


def test_a_lookup_chains_through_the_slugs_an_entry_carries(config: SiegeConfig) -> None:
    rank = config.rank(RankSlug("v7-gold-ii"))

    assert rank is not None
    assert_type(rank, RankEntity)
    assert_type(rank.tier, RankTierSlug)

    tier = config.rank_tier(rank.tier)

    assert tier is not None
    assert tier.display == "Gold"
    assert config.season(config.data.constants.slugs.current_season) is not None


def test_a_lookup_refuses_a_plain_string_or_a_slug_of_another_kind(config: SiegeConfig) -> None:
    platform = PlatformSlug("pc")

    assert config.map(platform) is None  # type: ignore[arg-type]  # pyright: ignore[reportArgumentType]
    assert config.rank("v7-gold-ii") is not None  # type: ignore[arg-type]  # pyright: ignore[reportArgumentType]
    assert config.platform_family(ALL_PLATFORM_FAMILIES) is None


def test_a_parameter_takes_its_slug_type_or_a_plain_string() -> None:
    api = FakeAPI(lambda _: json_response([]))
    api.client().profiles.list_matches("f67508fb-fd32-414e-8c8c-e1dff7b2eb92", season="y11s4", map=MapSlug("bank"))

    assert api.last.url.params["season"] == "y11s4"
    assert api.last.url.params["map"] == "bank"


def test_the_constant_for_every_platform_family_is_sent_as_all() -> None:
    api = FakeAPI(lambda _: json_response({"season": "vital-signal", "platform": "all", "ranks": []}))
    distribution = api.client().distributions.get_ranks(platform=ALL_PLATFORM_FAMILIES, season=SeasonSlug("x"))

    assert api.last.url.params["platform"] == "all"
    assert_type(distribution.platform, PlatformFamilySlug)


@pytest.mark.parametrize(
    "field",
    [(kind, field) for kind in MAPPING["kinds"] for field in kind["webhook_fields"]],
    ids=lambda pair: f"{pair[1]['event']} {pair[1]['path']}",
)
def test_webhook_event_fields_carry_the_slug_types_the_mapping_lists(field: tuple[dict[str, Any], Any]) -> None:
    kind, listed = field
    annotation: Any = WEBHOOK_MODELS[listed["event"]]

    for step in listed["path"].split("."):
        name = step.removesuffix("[]")
        annotation = get_type_hints(annotation)[name]
        if step.endswith("[]"):
            assert get_origin(annotation) is list
            annotation = get_args(annotation)[0]

    assert annotation is getattr(slugs, kind["type"]["python"])


@pytest.mark.parametrize("client", [StatsCC(None), AsyncStatsCC(None)], ids=["sync", "async"])
def test_path_parameters_take_their_slug_type(client: StatsCC | AsyncStatsCC) -> None:
    listed = {
        (parameter["operation"], parameter["name"]): getattr(slugs, kind["type"]["python"])
        for kind in MAPPING["kinds"]
        for parameter in kind["parameters"]
        if parameter["in"] == "path"
    }

    assert listed.keys() == PATH_PARAMETERS.keys()

    for key, slug_type in listed.items():
        resource, method, argument = PATH_PARAMETERS[key]
        hints = get_type_hints(getattr(getattr(client, resource), method))
        assert set(get_args(hints[argument])) == {slug_type, str}


def test_every_slug_type_is_a_new_type_over_str() -> None:
    types = [getattr(slugs, kind["type"]["python"]) for kind in MAPPING["kinds"]]

    assert all(isinstance(slug_type, NewType) and slug_type.__supertype__ is str for slug_type in types)
