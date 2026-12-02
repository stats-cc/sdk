"""Every error the SDK raises, and the mapping from a failed response's status and kind to its class."""

from __future__ import annotations

from functools import cached_property
from typing import cast

import httpx

from ._models import as_object, parse_list
from ._response import Quota, RateLimit, parse_retry_after
from .types.ids import RequestId
from .types.siege import ValidationIssue


class StatsCCError(Exception):
    """Base class of everything the SDK raises."""


class APIError(StatsCCError):
    """The API answered with a status outside 2xx."""

    status: int
    """HTTP status."""
    kind: str
    """Stable machine-readable code to branch on, such as `unknown_profile`."""
    message: str
    """Human-readable explanation, for developers."""
    request_id: RequestId | None
    """The request id the API assigned, for support requests."""
    headers: httpx.Headers
    """Response headers."""
    body: object
    """Parsed response body, or the raw text when it was not JSON."""
    rate_limit: RateLimit | None
    """Rate-limit state the response disclosed."""
    quota: Quota | None
    """Quota state the response disclosed."""

    def __init__(
        self,
        message: str,
        *,
        kind: str,
        status: int,
        headers: httpx.Headers,
        body: object,
        rate_limit: RateLimit | None = None,
        quota: Quota | None = None,
    ) -> None:
        super().__init__(message)
        self.message = message
        self.kind = kind
        self.status = status
        self.headers = headers
        self.body = body
        self.rate_limit = rate_limit
        self.quota = quota
        self.request_id = _read_string(body, "request_id") or headers.get("x-request-id")

    def __str__(self) -> str:
        text = f"{self.status} {self.kind}: {self.message}"
        return f"{text} (request id {self.request_id})" if self.request_id else text

    def __repr__(self) -> str:
        return (
            f"{type(self).__name__}(status={self.status!r}, kind={self.kind!r}, message={self.message!r}, "
            f"request_id={self.request_id!r})"
        )


class BadRequestError(APIError):
    """400: the request was malformed."""


class ValidationError(BadRequestError):
    """400 `validation_failure`: one or more parameters were rejected, each listed in `issues`."""

    @cached_property
    def issues(self) -> list[ValidationIssue]:
        """Every rejected parameter, with the path that names it and why."""
        raw = (as_object(self.body) or {}).get("issues")
        return parse_list(ValidationIssue, cast("list[object]", raw)) if isinstance(raw, list) else []


class AuthenticationError(APIError):
    """401: no credential the API accepts, such as a missing or unknown API key."""


class PermissionDeniedError(APIError):
    """403: the key may not make this request, such as a revoked application or an address outside the allowlist.

    `profile_not_allowed` is an application restricted to certain profiles reaching another, as a sandbox application
    always is to its test profiles.
    """


class MissingScopeError(PermissionDeniedError):
    """403 `missing_scope`: the application lacks a scope the route needs."""


class NotFoundError(APIError):
    """404: the profile, match, item, slug or webhook endpoint does not exist, such as `unknown_webhook`."""


class ConflictError(APIError):
    """409: the request conflicts with current state: `profile_update_too_soon` or `subscription_limit_reached`."""


class RateLimitError(APIError):
    """429 `rate_limited`: requests came faster than the application's rate. Raised once retries run out."""

    @cached_property
    def retry_after(self) -> float | None:
        """Seconds the API asked to wait, from `Retry-After`."""
        return parse_retry_after(self.headers)


class QuotaExceededError(APIError):
    """429 `quota_exceeded`: the daily or monthly quota is spent. Never retried, as it lasts until the window resets."""

    @cached_property
    def retry_after(self) -> float | None:
        """Seconds until the quota window resets, from `Retry-After`."""
        return parse_retry_after(self.headers)


class InternalServerError(APIError):
    """5xx: the API failed or shed the request. Raised once retries run out."""


class APIConnectionError(StatsCCError):
    """The request never got a response, such as a DNS failure or a dropped connection."""


class APITimeoutError(APIConnectionError):
    """The request ran past its timeout."""


class WebhookVerificationError(StatsCCError):
    """A webhook request failed verification: a missing header, a stale timestamp or no matching signature."""


_CLASS_BY_KIND: dict[tuple[int, str], type[APIError]] = {
    (400, "validation_failure"): ValidationError,
    (403, "missing_scope"): MissingScopeError,
    (429, "quota_exceeded"): QuotaExceededError,
}

_CLASS_BY_STATUS: dict[int, type[APIError]] = {
    400: BadRequestError,
    401: AuthenticationError,
    403: PermissionDeniedError,
    404: NotFoundError,
    409: ConflictError,
    429: RateLimitError,
}


def make_api_error(
    status: int,
    headers: httpx.Headers,
    body: object,
    rate_limit: RateLimit | None,
    quota: Quota | None,
) -> APIError:
    """Build the most specific error class for a failed response."""
    kind = _read_string(body, "kind") or _fallback_kind(status)
    message = _read_string(body, "message") or (
        body if isinstance(body, str) and body else f"Request failed with status {status}"
    )

    error_class = _error_class(status, kind)
    return error_class(
        message, kind=kind, status=status, headers=headers, body=body, rate_limit=rate_limit, quota=quota
    )


def _read_string(body: object, key: str) -> str | None:
    value = (as_object(body) or {}).get(key)
    return value if isinstance(value, str) and value else None


def _fallback_kind(status: int) -> str:
    """The kind of a failed response whose body names none, such as a proxy's HTML error page."""
    if status == 401:
        return "unauthorized"
    if status == 429:
        return "rate_limited"
    if status >= 500:
        return "internal"
    return "unknown"


def _error_class(status: int, kind: str) -> type[APIError]:
    by_kind = _CLASS_BY_KIND.get((status, kind))
    if by_kind is not None:
        return by_kind
    if status >= 500:
        return InternalServerError
    return _CLASS_BY_STATUS.get(status, APIError)
