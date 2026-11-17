from __future__ import annotations

from typing import Any, cast

import httpx

from ._models import as_object, parse_list
from ._response import Quota, RateLimit
from ._retry import parse_retry_after
from .types.ids import RequestId
from .types.siege import ValidationIssue

__all__ = [
    "APIConnectionError",
    "APIError",
    "APITimeoutError",
    "AuthenticationError",
    "BadRequestError",
    "ConflictError",
    "InternalServerError",
    "MissingScopeError",
    "NotFoundError",
    "PermissionDeniedError",
    "QuotaExceededError",
    "RateLimitError",
    "StatsCCError",
    "ValidationError",
    "WebhookVerificationError",
]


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

    issues: list[ValidationIssue]
    """Every rejected parameter, with the path that names it and why."""

    def __init__(self, message: str, **kwargs: Any) -> None:
        super().__init__(message, **kwargs)
        raw = (as_object(self.body) or {}).get("issues")
        self.issues = parse_list(ValidationIssue, cast("list[object]", raw)) if isinstance(raw, list) else []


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

    retry_after: float | None
    """Seconds the API asked to wait, from `Retry-After`."""

    def __init__(self, message: str, **kwargs: Any) -> None:
        super().__init__(message, **kwargs)
        self.retry_after = parse_retry_after(self.headers)


class QuotaExceededError(APIError):
    """429 `quota_exceeded`: the daily or monthly quota is spent. Never retried, as it lasts until the window resets."""

    retry_after: float | None
    """Seconds until the quota window resets, from `Retry-After`."""

    def __init__(self, message: str, **kwargs: Any) -> None:
        super().__init__(message, **kwargs)
        self.retry_after = parse_retry_after(self.headers)


class InternalServerError(APIError):
    """5xx: the API failed or shed the request. Raised once retries run out."""


class APIConnectionError(StatsCCError):
    """The request never got a response, such as a DNS failure or a dropped connection."""


class APITimeoutError(APIConnectionError):
    """The request ran past its timeout."""


class WebhookVerificationError(StatsCCError):
    """A webhook request failed verification: a missing header, a stale timestamp or no matching signature."""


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
    kwargs: dict[str, Any] = {
        "kind": kind,
        "status": status,
        "headers": headers,
        "body": body,
        "rate_limit": rate_limit,
        "quota": quota,
    }
    error_class: type[APIError]
    if status == 400:
        error_class = ValidationError if kind == "validation_failure" else BadRequestError
    elif status == 401:
        error_class = AuthenticationError
    elif status == 403:
        error_class = MissingScopeError if kind == "missing_scope" else PermissionDeniedError
    elif status == 404:
        error_class = NotFoundError
    elif status == 409:
        error_class = ConflictError
    elif status == 429:
        error_class = QuotaExceededError if kind == "quota_exceeded" else RateLimitError
    elif status >= 500:
        error_class = InternalServerError
    else:
        error_class = APIError
    return error_class(message, **kwargs)


def _fallback_kind(status: int) -> str:
    if status == 401:
        return "unauthorized"
    if status == 429:
        return "rate_limited"
    if status >= 500:
        return "internal"
    return "unknown"


def _read_string(body: object, key: str) -> str | None:
    value = (as_object(body) or {}).get(key)
    return value if isinstance(value, str) and value else None
