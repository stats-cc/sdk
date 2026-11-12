"""Standard Webhooks signature verification, as the developer platform spec's §10 describes it."""

from __future__ import annotations

import base64
import binascii
import hashlib
import hmac
import json
import time
from collections.abc import Iterable, Sequence
from datetime import datetime
from typing import Protocol, cast

from ._exceptions import WebhookVerificationError
from ._models import as_object, parse
from .types.webhooks import MatchCompletedEvent, ProfileUpdatedEvent, UnknownWebhookEvent, WebhookEvent

__all__ = ["DEFAULT_TOLERANCE", "WebhookHeaders", "verify_signature", "verify_webhook"]

SECRET_PREFIX = "whsec_"
DEFAULT_TOLERANCE = 300
"""Seconds the `webhook-timestamp` may differ from now in either direction."""

_EVENTS: dict[str, type[MatchCompletedEvent] | type[ProfileUpdatedEvent]] = {
    "match.completed": MatchCompletedEvent,
    "profile.updated": ProfileUpdatedEvent,
}


class _HeaderMapping(Protocol):
    def items(self) -> Iterable[tuple[str, str]]: ...


WebhookHeaders = _HeaderMapping | Iterable[tuple[str, str]]
"""Request headers in any common shape: a dict, the headers object of Starlette, Django, Flask or httpx, or pairs."""

Payload = str | bytes | bytearray | memoryview
"""The raw request body."""


def verify_webhook(
    payload: Payload,
    headers: WebhookHeaders,
    secret: str | Sequence[str],
    *,
    tolerance: float = DEFAULT_TOLERANCE,
    now: float | datetime | None = None,
) -> WebhookEvent:
    """Verify a webhook request by its Standard Webhooks signature and return the typed event.

    Pass the raw body exactly as received, before any JSON parsing, and the endpoint's signing secret, `whsec_...`.
    While rolling secrets, pass both: a request verifies when any signature matches any secret.

    An event of a type this version does not know yet is returned as an `UnknownWebhookEvent` rather than refused.

    Raises `WebhookVerificationError` when a header is missing, the timestamp is more than `tolerance` seconds from
    now, no signature matches, or the body is not a JSON object.
    """
    body = verify_signature(payload, headers, secret, tolerance=tolerance, now=now)
    try:
        document: object = json.loads(body)
    except ValueError:
        raise WebhookVerificationError("The webhook body is not JSON") from None
    event = as_object(document)
    if event is None:
        raise WebhookVerificationError("The webhook body is not a JSON object")
    event_type = event.get("type")
    model = _EVENTS.get(event_type) if isinstance(event_type, str) else None
    if model is None:
        return parse(UnknownWebhookEvent, event)
    return parse(model, event)


def verify_signature(
    payload: Payload,
    headers: WebhookHeaders,
    secret: str | Sequence[str],
    *,
    tolerance: float = DEFAULT_TOLERANCE,
    now: float | datetime | None = None,
) -> bytes:
    """Verify a webhook request's signature and timestamp, and return the raw body as bytes.

    The same checks as `verify_webhook`, without parsing the body: for a body that is not a stats.cc event, such as
    the Standard Webhooks reference vector.
    """
    found = _read_headers(headers)
    message_id = found.get("webhook-id")
    timestamp = found.get("webhook-timestamp")
    signature_header = found.get("webhook-signature")
    if not message_id or not timestamp or signature_header is None:
        raise WebhookVerificationError("Missing webhook-id, webhook-timestamp or webhook-signature header")

    _check_timestamp(timestamp, tolerance, now)

    body = _to_bytes(payload)
    secrets = [secret] if isinstance(secret, str) else list(secret)
    if not secrets:
        raise ValueError("verify_webhook needs at least one secret")
    keys = [_secret_key(value) for value in secrets]

    signed = f"{message_id}.{timestamp}.".encode() + body
    signatures = [
        value.encode()
        for version, _, value in (entry.partition(",") for entry in signature_header.split(" "))
        if version == "v1" and value
    ]
    for key in keys:
        expected = base64.b64encode(hmac.new(key, signed, hashlib.sha256).digest())
        if any(hmac.compare_digest(expected, signature) for signature in signatures):
            return body
    raise WebhookVerificationError("No webhook signature matches the secret")


def _read_headers(headers: WebhookHeaders) -> dict[str, str]:
    """Find the three webhook headers, matched case-insensitively, joining repeated values with a space."""
    items = getattr(headers, "items", None)
    pairs = cast("Iterable[tuple[str, str]]", items() if callable(items) else headers)
    found: dict[str, str] = {}
    for key, value in pairs:
        name = key.lower()
        if name in ("webhook-id", "webhook-timestamp", "webhook-signature"):
            found[name] = f"{found[name]} {value}" if name in found else value
    return found


def _check_timestamp(value: str, tolerance: float, now: float | datetime | None) -> None:
    if not value.isascii() or not value.isdigit():
        raise WebhookVerificationError("The webhook-timestamp header is not a Unix timestamp")
    if now is None:
        current = time.time()
    elif isinstance(now, datetime):
        current = now.timestamp()
    else:
        current = now
    drift = int(value) - int(current)
    if drift < -tolerance:
        raise WebhookVerificationError("The webhook timestamp is too old")
    if drift > tolerance:
        raise WebhookVerificationError("The webhook timestamp is in the future")


def _secret_key(secret: str) -> bytes:
    encoded = secret.removeprefix(SECRET_PREFIX)
    try:
        return base64.b64decode(encoded, validate=True)
    except (binascii.Error, ValueError):
        raise ValueError("The webhook secret is not `whsec_` followed by base64") from None


def _to_bytes(payload: Payload) -> bytes:
    if isinstance(payload, str):
        return payload.encode()
    try:
        return memoryview(payload).tobytes()
    except TypeError:
        raise TypeError("The webhook payload must be the raw body as str or bytes, not a parsed object") from None
