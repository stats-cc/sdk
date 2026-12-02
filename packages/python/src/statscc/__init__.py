"""The stats.cc Rainbow Six Siege API SDK."""

from ._client import (
    DEFAULT_BASE_URL,
    DEFAULT_MAX_RETRIES,
    DEFAULT_MAX_RETRY_DELAY,
    DEFAULT_TIMEOUT,
    AsyncStatsCC,
    StatsCC,
)
from ._config_cache import AsyncBackgroundRefresh, BackgroundRefresh, ConfigCacheOptions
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
from .types import slugs as _slugs
from .types.config import SiegeConfig
from .types.slugs import *  # noqa: F403
from .types.webhooks import (
    MatchEndedEvent,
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
    "AsyncBackgroundRefresh",
    "AsyncPage",
    "AsyncPaginator",
    "AsyncStatsCC",
    "AuthenticationError",
    "BackgroundRefresh",
    "BadRequestError",
    "ConfigCacheOptions",
    "ConflictError",
    "InternalServerError",
    "MatchEndedEvent",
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
    "SiegeConfig",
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

__all__ += _slugs.__all__
