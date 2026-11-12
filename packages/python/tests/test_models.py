from __future__ import annotations

from datetime import UTC, datetime

from statscc._models import parse, parse_list
from statscc.types import BaseMatchEntity, BatchProfilesBody, SearchProfileEntity

MATCH = {
    "id": "7d1faf77-1b21-4ad3-b6df-3368e087a9f4",
    "datacenter": "east-us",
    "end_reason": "finished",
    "map": "club-house",
    "mode": "ranked-bomb",
    "playlist": "ranked",
    "scores": [4, 2],
    "started_at": "2025-07-14T18:20:31Z",
    "ended_at": "2025-07-14T18:42:10Z",
}


def test_validates_a_body_that_matches_the_document() -> None:
    match = parse(BaseMatchEntity, MATCH)
    assert match.scores == [4, 2]
    assert match.started_at == datetime(2025, 7, 14, 18, 20, 31, tzinfo=UTC)
    assert match.model_fields_set >= {"id", "scores"}


def test_keeps_fields_the_document_does_not_know_yet() -> None:
    match = parse(BaseMatchEntity, {**MATCH, "new_field": {"x": 1}})
    assert match.model_extra == {"new_field": {"x": 1}}


def test_keeps_a_stray_value_and_types_the_rest() -> None:
    match = parse(BaseMatchEntity, {**MATCH, "scores": ["four", 2]})
    assert match.scores == ["four", 2]
    assert match.ended_at == datetime(2025, 7, 14, 18, 42, 10, tzinfo=UTC)


def test_builds_a_model_missing_a_required_field() -> None:
    partial = {key: value for key, value in MATCH.items() if key != "datacenter"}
    match = parse(BaseMatchEntity, partial)
    assert match.id == MATCH["id"]
    assert "datacenter" not in match.model_fields_set


def test_keeps_an_unknown_enum_value() -> None:
    fields = SearchProfileEntity.model_fields
    literal_field = next(name for name, info in fields.items() if "Literal" in repr(info.annotation))
    results = parse_list(SearchProfileEntity, [{literal_field: "brand_new_value"}])
    assert getattr(results[0], literal_field) == "brand_new_value"


def test_parses_lists_and_passes_non_objects_through() -> None:
    assert parse_list(BatchProfilesBody, [{"profile_ids": ["a"]}])[0].profile_ids == ["a"]
    result: object = parse(BatchProfilesBody, "not an object")
    assert result == "not an object"
