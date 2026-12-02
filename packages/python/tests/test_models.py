"""Building models from JSON, and keeping a value the document does not list rather than refusing it."""

from __future__ import annotations

from typing import Any

from statscc._models import parse, parse_list
from statscc.types import BaseMatchEntity, BatchProfilesBody, SearchProfileEntity

from .document import example


def documented(schema: str) -> Any:
    """The document's example of a component schema."""
    return example({"$ref": f"#/components/schemas/{schema}"})


MATCH = documented("BaseMatchEntity")


def test_validates_a_body_that_matches_the_document() -> None:
    match = parse(BaseMatchEntity, MATCH)
    assert match.scores == MATCH["scores"]
    assert match.started_at.isoformat().replace("+00:00", "Z") == MATCH["started_at"]
    assert match.model_fields_set >= {"id", "scores"}


def test_keeps_fields_the_document_does_not_know_yet() -> None:
    match = parse(BaseMatchEntity, {**MATCH, "new_field": {"x": 1}})
    assert match.model_extra == {"new_field": {"x": 1}}


def test_keeps_a_stray_value_and_types_the_rest() -> None:
    match = parse(BaseMatchEntity, {**MATCH, "scores": ["four", 2]})
    assert match.scores == ["four", 2]
    assert match.ended_at.isoformat().replace("+00:00", "Z") == MATCH["ended_at"]


def test_builds_a_model_missing_a_required_field() -> None:
    partial = {key: value for key, value in MATCH.items() if key != "datacenter"}
    match = parse(BaseMatchEntity, partial)
    assert match.id == MATCH["id"]
    assert "datacenter" not in match.model_fields_set


def test_keeps_an_enum_value_the_document_does_not_list() -> None:
    [result] = parse_list(SearchProfileEntity, [{**documented("SearchProfileEntity"), "type": "vanity"}])
    assert result.type == "vanity"  # type: ignore[comparison-overlap]


def test_parses_lists_and_passes_non_objects_through() -> None:
    assert parse_list(BatchProfilesBody, [{"profile_ids": ["a"]}])[0].profile_ids == ["a"]
    result: object = parse(BatchProfilesBody, "not an object")
    assert result == "not an object"
