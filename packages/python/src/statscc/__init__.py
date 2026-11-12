"""The stats.cc Rainbow Six Siege API SDK."""

from ._client import (
    DEFAULT_BASE_URL,
    DEFAULT_MAX_RETRIES,
    DEFAULT_MAX_RETRY_DELAY,
    DEFAULT_TIMEOUT,
    AsyncStatsCC,
    StatsCC,
)
from ._exceptions import (
    APIConnectionError,
    APIError,
    APITimeoutError,
    AuthenticationError,
    BadRequestError,
    ConflictError,
    InternalServerError,
    MissingScopeError,
    NotFoundError,
    PermissionDeniedError,
    QuotaExceededError,
    RateLimitError,
    StatsCCError,
    ValidationError,
    WebhookVerificationError,
)
from ._pagination import AsyncPage, AsyncPaginator, SyncPage
from ._response import APIResponse, Quota, RateLimit, ResponseMeta
from ._types import NOT_GIVEN, NotGiven, RequestOptions, Timeout
from ._version import __version__
from ._webhooks import WebhookHeaders, verify_signature, verify_webhook
from .types.webhooks import (
    MatchCompletedEvent,
    ProfileUpdatedEvent,
    UnknownWebhookEvent,
    WebhookEvent,
    WebhookEventType,
)

__all__ = [
    "DEFAULT_BASE_URL",
    "DEFAULT_MAX_RETRIES",
    "DEFAULT_MAX_RETRY_DELAY",
    "DEFAULT_TIMEOUT",
    "NOT_GIVEN",
    "APIConnectionError",
    "APIError",
    "APIResponse",
    "APITimeoutError",
    "AsyncPage",
    "AsyncPaginator",
    "AsyncStatsCC",
    "AuthenticationError",
    "BadRequestError",
    "ConflictError",
    "InternalServerError",
    "MatchCompletedEvent",
    "MissingScopeError",
    "NotFoundError",
    "NotGiven",
    "PermissionDeniedError",
    "ProfileUpdatedEvent",
    "Quota",
    "QuotaExceededError",
    "RateLimit",
    "RateLimitError",
    "RequestOptions",
    "ResponseMeta",
    "StatsCC",
    "StatsCCError",
    "SyncPage",
    "Timeout",
    "UnknownWebhookEvent",
    "ValidationError",
    "WebhookEvent",
    "WebhookEventType",
    "WebhookHeaders",
    "WebhookVerificationError",
    "__version__",
    "verify_signature",
    "verify_webhook",
]
