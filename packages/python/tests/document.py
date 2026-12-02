"""Responses built from the pinned OpenAPI document, so a test serves what the API documents rather than a guess."""

from __future__ import annotations

import json
from functools import cache
from pathlib import Path
from typing import Any

import httpx

DOCUMENT = Path(__file__).resolve().parents[3] / "openapi" / "siege.json"
REQUEST_ID = "req_01jcq7w8zk5m3n4p6r8t0v2x4z"
"""The request id a documented error example answers under, since the examples carry none."""

Schema = dict[str, Any]


@cache
def document() -> Schema:
    """The pinned document, read once."""
    parsed: Schema = json.loads(DOCUMENT.read_text(encoding="utf-8"))
    return parsed


def operations() -> list[tuple[str, str, Schema]]:
    """Every operation as its method, path template and spec."""
    return [(method.upper(), path, spec) for path, item in document()["paths"].items() for method, spec in item.items()]


def operation(operation_id: str) -> Schema:
    """The spec of one operation."""
    return next(spec for _, _, spec in operations() if spec["operationId"] == operation_id)


def example_body(operation_id: str) -> Any:
    """A 200 body for the operation from the document's examples, or `None` when it answers no body."""
    content = operation(operation_id)["responses"].get("200", {}).get("content", {}).get("application/json")
    if content is None:
        return None
    return content["example"] if "example" in content else example(content["schema"])


def example_error(operation_id: str, status: int) -> httpx.Response:
    """The operation's documented error response for `status`, its example body under a request id."""
    content = operation(operation_id)["responses"][str(status)]["content"]["application/json"]
    body = content["example"]
    return httpx.Response(status, json=body, headers={"x-request-id": body.get("request_id", REQUEST_ID)})


def example(schema: Schema, depth: int = 0) -> Any:
    """An instance of `schema`, from its example where it has one, and built from its parts otherwise."""
    if depth > 40:
        raise RecursionError("schema nests too deep")
    ref = schema.get("$ref")
    if isinstance(ref, str):
        return example(document()["components"]["schemas"][ref.rsplit("/", 1)[-1]], depth + 1)
    if "example" in schema:
        return schema["example"]

    for union in ("oneOf", "anyOf"):
        if union in schema:
            member = next((part for part in schema[union] if part.get("type") != "null"), None)
            return None if member is None else example(member, depth + 1)

    if "allOf" in schema:
        merged: dict[str, Any] = {}

        for part in schema["allOf"]:
            merged.update(example(part, depth + 1) or {})

        return merged

    if schema.get("enum"):
        return schema["enum"][0]
    kinds: Any = schema.get("type")
    kind: Any = next((k for k in kinds if k != "null"), None) if isinstance(kinds, list) else kinds
    if kind == "object":
        built = {name: example(part, depth + 1) for name, part in schema.get("properties", {}).items()}
        if isinstance(schema.get("additionalProperties"), dict):
            built["key"] = example(schema["additionalProperties"], depth + 1)
        return built

    if kind == "array":
        return [example(schema["items"], depth + 1)] if "items" in schema else []
    if kind == "string":
        return "2026-11-12T18:02:44Z" if schema.get("format") == "date-time" else "text"
    if kind in ("integer", "number"):
        return 1
    if kind == "boolean":
        return True
    return None
