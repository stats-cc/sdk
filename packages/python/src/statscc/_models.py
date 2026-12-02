"""Turning JSON into the generated models without ever refusing a response.

A body is validated against its model first. When a field strays from the OpenAPI document, such as an enum value the
document does not list yet, the model is built field by field instead: every field that validates is typed, and the
one that does not keeps the value the API sent. A new API field lands in the model's extra fields.
"""

from __future__ import annotations

import inspect
import logging
import types
from functools import cache
from typing import Annotated, Any, TypeVar, Union, cast, get_args, get_origin, get_type_hints

import pydantic

T = TypeVar("T")

_log = logging.getLogger("statscc")


def parse(model: type[T], data: object) -> T:
    """Build `model` from a JSON value."""
    return cast("T", _construct(model, data))


def parse_list(model: type[T], data: object) -> list[T]:
    """Build a list of `model` from a JSON array."""
    return cast("list[T]", _construct(list[model], data))  # type: ignore[valid-type]


def as_object(value: object) -> dict[str, object] | None:
    """Return a JSON object as a dict, or `None` for any other value."""
    return cast("dict[str, object]", value) if isinstance(value, dict) else None


def _construct(annotation: Any, value: object) -> Any:
    """Validate `value` as `annotation`, falling back to a field-by-field build when it does not validate."""
    try:
        return _adapter(annotation).validate_python(value)
    except pydantic.ValidationError as err:
        _log.debug("response does not match the OpenAPI document", extra={"type": repr(annotation), "err": err})
        return _loose(annotation, value)


@cache
def _adapter(annotation: Any) -> pydantic.TypeAdapter[Any]:
    return pydantic.TypeAdapter(annotation)


def _validates(annotation: Any, value: object) -> tuple[bool, Any]:
    try:
        return True, _adapter(annotation).validate_python(value)
    except pydantic.ValidationError:
        return False, None


def _loose(annotation: Any, value: object) -> Any:
    origin = get_origin(annotation)
    args = get_args(annotation)

    if origin is Annotated:
        return _loose(args[0], value)

    if origin is Union or origin is types.UnionType:
        members = [arg for arg in args if arg is not type(None)]
        if value is None and len(members) < len(args):
            return None

        for member in members:
            ok, result = _validates(member, value)
            if ok:
                return result

        mapping = as_object(value)

        for member in members:
            if _is_model(member) and mapping is not None:
                return _loose(member, mapping)

        return value

    if origin is list and isinstance(value, list):
        item = args[0] if args else Any
        return [_construct(item, entry) for entry in cast("list[object]", value)]

    if origin is dict and isinstance(value, dict):
        item = args[1] if len(args) == 2 else Any
        return {key: _construct(item, entry) for key, entry in cast("dict[str, object]", value).items()}

    if _is_model(annotation) and isinstance(value, dict):
        model = cast("type[pydantic.BaseModel]", annotation)
        raw = cast("dict[str, object]", value)
        fields: dict[str, Any] = {}
        consumed: set[str] = set()
        hints = _hints(model)

        for name, info in model.model_fields.items():
            key = info.alias or name
            if key in raw:
                fields[name] = _construct(hints.get(name, info.annotation), raw[key])
                consumed.add(key)

        extra = {key: entry for key, entry in raw.items() if key not in consumed}
        return model.model_construct(_fields_set=set(fields), **fields, **extra)

    return value


@cache
def _hints(model: type[pydantic.BaseModel]) -> dict[str, Any]:
    """Return a model's field annotations with forward references resolved."""
    return get_type_hints(model)


def _is_model(annotation: Any) -> bool:
    return inspect.isclass(annotation) and issubclass(annotation, pydantic.BaseModel)
