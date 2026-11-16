from __future__ import annotations

import builtins
from collections.abc import Sequence
from datetime import datetime
from functools import cached_property

from .._models import parse, parse_list
from .._pagination import AsyncPaginator, PageRules, Query, SyncPage
from .._resource import AsyncAPIResource, SyncAPIResource, async_with_response, with_response
from .._response import ResponseMeta
from .._transport import AsyncTransport, SyncTransport, segment
from .._types import RequestOptions
from .._webhooks import DEFAULT_TOLERANCE, Payload, WebhookHeaders, verify_signature, verify_webhook
from ..types.ids import WebhookId
from ..types.siege import (
    WebhookEntity,
    WebhookProfileEntity,
    WebhookProfilesAddedEntity,
    WebhookProfilesPageEntity,
    WebhookProfilesRemovedEntity,
)
from ..types.webhooks import WebhookEvent

__all__ = [
    "AsyncWebhookProfiles",
    "AsyncWebhookProfilesWithResponse",
    "AsyncWebhooks",
    "AsyncWebhooksWithResponse",
    "WebhookProfileListPage",
    "WebhookProfiles",
    "WebhookProfilesWithResponse",
    "Webhooks",
    "WebhooksWithResponse",
]

WebhookProfileListPage = SyncPage[WebhookProfilesPageEntity, WebhookProfileEntity]
"""A page of an endpoint's subscribed profiles. Iterate it to follow `next_cursor` through every page."""

_RULES: PageRules[WebhookProfilesPageEntity, WebhookProfileEntity] = PageRules(
    items=lambda page: page.profiles,
    next_query=lambda page, query: None if page.next_cursor is None else {**query, "cursor": page.next_cursor},
)


class _Verifier:
    def verify(
        self,
        payload: Payload,
        headers: WebhookHeaders,
        secret: str | Sequence[str],
        *,
        tolerance: float = DEFAULT_TOLERANCE,
        now: float | datetime | None = None,
    ) -> WebhookEvent:
        """Verify a webhook request by its Standard Webhooks signature and return the typed event.

        Pass the raw body, before any JSON parsing, the request headers, and the endpoint's signing secret. Pass
        several secrets while rolling one. Needs no API key and makes no request. Raises `WebhookVerificationError`
        when the request does not verify.
        """
        return verify_webhook(payload, headers, secret, tolerance=tolerance, now=now)

    def verify_signature(
        self,
        payload: Payload,
        headers: WebhookHeaders,
        secret: str | Sequence[str],
        *,
        tolerance: float = DEFAULT_TOLERANCE,
        now: float | datetime | None = None,
    ) -> bytes:
        """Verify a webhook request's signature and timestamp without parsing the body, and return the body."""
        return verify_signature(payload, headers, secret, tolerance=tolerance, now=now)


class Webhooks(SyncAPIResource, _Verifier):
    """Webhooks: the application's endpoints and their profile subscriptions, and verification of their requests.

    The endpoint and subscription routes need a secret key with the `webhooks` scope. Verification needs no key.
    """

    def __init__(self, transport: SyncTransport) -> None:
        super().__init__(transport)
        self.profiles = WebhookProfiles(transport)
        """Profile subscriptions of an endpoint."""

    def list(self, *, options: RequestOptions | None = None) -> builtins.list[WebhookEntity]:
        """`GET /v2/webhooks`: the application's endpoints."""
        raw = self._request("GET", "/v2/webhooks", options=options)
        return parse_list(WebhookEntity, raw.data)

    @cached_property
    def with_response(self) -> WebhooksWithResponse:
        """The same methods, returning the body together with the response's metadata."""
        return WebhooksWithResponse(self)


class AsyncWebhooks(AsyncAPIResource, _Verifier):
    """Webhooks: the application's endpoints and their profile subscriptions, and verification of their requests.

    The endpoint and subscription routes need a secret key with the `webhooks` scope. Verification needs no key and
    is synchronous, as it makes no request.
    """

    def __init__(self, transport: AsyncTransport) -> None:
        super().__init__(transport)
        self.profiles = AsyncWebhookProfiles(transport)
        """Profile subscriptions of an endpoint."""

    async def list(self, *, options: RequestOptions | None = None) -> builtins.list[WebhookEntity]:
        """`GET /v2/webhooks`: the application's endpoints."""
        raw = await self._request("GET", "/v2/webhooks", options=options)
        return parse_list(WebhookEntity, raw.data)

    @cached_property
    def with_response(self) -> AsyncWebhooksWithResponse:
        """The same methods, returning the body together with the response's metadata."""
        return AsyncWebhooksWithResponse(self)


class WebhookProfiles(SyncAPIResource):
    """Profile subscriptions of a webhook endpoint. Each call counts once against the quota."""

    def list(
        self, webhook_id: WebhookId, *, cursor: str | None = None, options: RequestOptions | None = None
    ) -> WebhookProfileListPage:
        """`GET /v2/webhooks/{webhook_id}/profiles`: a page of subscribed profiles. Iterate it to walk them all."""
        path = f"/v2/webhooks/{segment(webhook_id)}/profiles"

        def fetch(query: Query) -> tuple[WebhookProfilesPageEntity, ResponseMeta]:
            raw = self._request("GET", path, query=query, options=options)
            return parse(WebhookProfilesPageEntity, raw.data), raw.meta

        query: Query = {"cursor": cursor}
        data, response = fetch(query)
        return SyncPage(data, response, query, fetch, _RULES)

    def add(
        self, webhook_id: WebhookId, *, profile_ids: Sequence[str], options: RequestOptions | None = None
    ) -> WebhookProfilesAddedEntity:
        """`PUT /v2/webhooks/{webhook_id}/profiles`: subscribe 1 to 100 profiles.

        Raises `ConflictError` with kind `subscription_limit_reached`, adding none, when the application's cap would
        be passed, and `NotFoundError` with kind `unknown_webhook` for an endpoint the application does not own.
        """
        path = f"/v2/webhooks/{segment(webhook_id)}/profiles"
        raw = self._request("PUT", path, body={"profile_ids": list(profile_ids)}, options=options)
        return parse(WebhookProfilesAddedEntity, raw.data)

    def remove(
        self, webhook_id: WebhookId, *, profile_ids: Sequence[str], options: RequestOptions | None = None
    ) -> WebhookProfilesRemovedEntity:
        """`DELETE /v2/webhooks/{webhook_id}/profiles`: unsubscribe 1 to 100 profiles."""
        path = f"/v2/webhooks/{segment(webhook_id)}/profiles"
        raw = self._request("DELETE", path, body={"profile_ids": list(profile_ids)}, options=options)
        return parse(WebhookProfilesRemovedEntity, raw.data)

    @cached_property
    def with_response(self) -> WebhookProfilesWithResponse:
        """The same methods, returning the body together with the response's metadata. Pages carry `response`."""
        return WebhookProfilesWithResponse(self)


class AsyncWebhookProfiles(AsyncAPIResource):
    """Profile subscriptions of a webhook endpoint. Each call counts once against the quota."""

    def list(
        self, webhook_id: WebhookId, *, cursor: str | None = None, options: RequestOptions | None = None
    ) -> AsyncPaginator[WebhookProfilesPageEntity, WebhookProfileEntity]:
        """`GET /v2/webhooks/{webhook_id}/profiles`: `await` for a page of subscribed profiles, or `async for` all."""
        path = f"/v2/webhooks/{segment(webhook_id)}/profiles"

        async def fetch(query: Query) -> tuple[WebhookProfilesPageEntity, ResponseMeta]:
            raw = await self._request("GET", path, query=query, options=options)
            return parse(WebhookProfilesPageEntity, raw.data), raw.meta

        return AsyncPaginator({"cursor": cursor}, fetch, _RULES)

    async def add(
        self, webhook_id: WebhookId, *, profile_ids: Sequence[str], options: RequestOptions | None = None
    ) -> WebhookProfilesAddedEntity:
        """`PUT /v2/webhooks/{webhook_id}/profiles`: subscribe 1 to 100 profiles.

        Raises `ConflictError` with kind `subscription_limit_reached`, adding none, when the application's cap would
        be passed, and `NotFoundError` with kind `unknown_webhook` for an endpoint the application does not own.
        """
        path = f"/v2/webhooks/{segment(webhook_id)}/profiles"
        raw = await self._request("PUT", path, body={"profile_ids": list(profile_ids)}, options=options)
        return parse(WebhookProfilesAddedEntity, raw.data)

    async def remove(
        self, webhook_id: WebhookId, *, profile_ids: Sequence[str], options: RequestOptions | None = None
    ) -> WebhookProfilesRemovedEntity:
        """`DELETE /v2/webhooks/{webhook_id}/profiles`: unsubscribe 1 to 100 profiles."""
        path = f"/v2/webhooks/{segment(webhook_id)}/profiles"
        raw = await self._request("DELETE", path, body={"profile_ids": list(profile_ids)}, options=options)
        return parse(WebhookProfilesRemovedEntity, raw.data)

    @cached_property
    def with_response(self) -> AsyncWebhookProfilesWithResponse:
        """The same methods, returning the body together with the response's metadata. Pages carry `response`."""
        return AsyncWebhookProfilesWithResponse(self)


class WebhooksWithResponse:
    """`Webhooks` methods that return an `APIResponse`."""

    def __init__(self, webhooks: Webhooks) -> None:
        self.list = with_response(webhooks.list)


class AsyncWebhooksWithResponse:
    """`AsyncWebhooks` methods that return an `APIResponse`."""

    def __init__(self, webhooks: AsyncWebhooks) -> None:
        self.list = async_with_response(webhooks.list)


class WebhookProfilesWithResponse:
    """`WebhookProfiles` methods that return an `APIResponse`."""

    def __init__(self, profiles: WebhookProfiles) -> None:
        self.add = with_response(profiles.add)
        self.remove = with_response(profiles.remove)


class AsyncWebhookProfilesWithResponse:
    """`AsyncWebhookProfiles` methods that return an `APIResponse`."""

    def __init__(self, profiles: AsyncWebhookProfiles) -> None:
        self.add = async_with_response(profiles.add)
        self.remove = async_with_response(profiles.remove)
