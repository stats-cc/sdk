"""The ids the developer platform hands out.

Each is a prefix and a 26-character Crockford ULID in lowercase, such as `wh_01jcq7w8zk5m3n4p6r8t0v2x4z`, and a `str`
here: the SDK sends an id as it was given and never checks one. The API reads the ULID in either case and answers
anything else with a 400 `validation_failure` whose issue has kind `invalid_id`. Profile and match ids are UUIDs.

The document names `RequestId` and `WebhookId` as schemas, which the generated models inline as `str`, so the names are
given here beside `WebhookEventId`, which only a webhook request carries.
"""

from __future__ import annotations

from typing import TypeAlias

__all__ = ["RequestId", "WebhookEventId", "WebhookId"]

RequestId: TypeAlias = str
"""The id the API answered a request under, `req_` and a ULID, such as `req_01jcq7w8zk5m3n4p6r8t0v2x4z`.

The `x-request-id` header and an error body's `request_id` carry the same one.
"""

WebhookId: TypeAlias = str
"""A webhook endpoint's id, `wh_` and a ULID, such as `wh_01jcq7w8zk5m3n4p6r8t0v2x4z`."""

WebhookEventId: TypeAlias = str
"""A webhook event's id, `evt_` and a ULID, such as `evt_01jcq7w8zk5m3n4p6r8t0v2x4z`.

Every retry of an event repeats it, in the body's `id` and the `webhook-id` header alike.
"""
