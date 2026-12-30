"""The clients: their options, their resources and the lifetime of their connection pool."""

from __future__ import annotations

import copy
import os
from abc import ABC, abstractmethod
from collections.abc import Mapping
from types import TracebackType
from typing import Self

import httpx

from ._config_cache import AsyncConfigCache, ConfigCacheOptions, SyncConfigCache, cache_options
from ._response import ResponseMeta
from ._transport import AsyncTransport, ResponseState, Settings, SyncTransport
from ._types import NOT_GIVEN, NotGiven, Timeout
from .resources.bans import AsyncBans, Bans
from .resources.config import AsyncConfig, Config
from .resources.distributions import AsyncDistributions, Distributions
from .resources.items import AsyncItems, Items
from .resources.leaderboards import AsyncLeaderboards, Leaderboards
from .resources.matches import AsyncMatches, Matches
from .resources.profiles import AsyncProfiles, Profiles
from .resources.stats import AsyncStats, Stats
from .resources.webhooks import AsyncWebhooks, Webhooks

DEFAULT_BASE_URL = "https://api.stats.cc/siege"
"""The production Siege API."""
DEFAULT_TIMEOUT = 30.0
"""Seconds each attempt may take."""
DEFAULT_MAX_RETRIES = 2
"""Retries of a 429 or 5xx response, a timeout or a connection failure."""
DEFAULT_MAX_RETRY_DELAY = 60.0
"""Longest `Retry-After` in seconds the client waits out. A longer one raises at once."""


class _BaseClient(ABC):
    """What `StatsCC` and `AsyncStatsCC` share: resolved settings, the latest response, and copies with new options."""

    _settings: Settings
    _state: ResponseState
    _owns_http: bool
    _owns_cache: bool

    @abstractmethod
    def _wire(self, settings: Settings) -> None:
        """Adopt `settings` and build the transport and resources on them."""

    @property
    def api_key(self) -> str | None:
        """The API key the client sends, if any."""
        return self._settings.api_key

    @property
    def base_url(self) -> str:
        """The API address requests go to."""
        return self._settings.base_url

    @property
    def last_response(self) -> ResponseMeta | None:
        """The status, request id, rate-limit and quota state of the latest response, retries included.

        Shared with every copy `with_options` made. With requests in flight at once, prefer `with_response` on the
        resource.
        """
        return self._state.last

    def with_options(
        self,
        *,
        api_key: str | NotGiven | None = NOT_GIVEN,
        base_url: str | None = None,
        timeout: Timeout | None = None,
        max_retries: int | None = None,
        max_retry_delay: float | None = None,
        headers: Mapping[str, str] | None = None,
    ) -> Self:
        """Return a copy of the client with some options changed, sharing its connection pool and config cache.

        `headers` are merged.
        """
        current = self._settings
        clone = copy.copy(self)
        clone._owns_http = False
        clone._owns_cache = False
        clone._wire(
            Settings(
                api_key=current.api_key if isinstance(api_key, NotGiven) else api_key,
                base_url=base_url or current.base_url,
                timeout=current.timeout if timeout is None else timeout,
                max_retries=current.max_retries if max_retries is None else max_retries,
                max_retry_delay=current.max_retry_delay if max_retry_delay is None else max_retry_delay,
                headers={**current.headers, **(headers or {})},
            )
        )

        return clone


class StatsCC(_BaseClient):
    """The stats.cc Siege API client.

    ```python
    from statscc import StatsCC

    client = StatsCC("scc_...")
    profile = client.profiles.get_by_username("pc", "Nordwind")
    ```

    `Nordwind` is a placeholder for a real player's username: one that matches no profile raises `NotFoundError` with
    kind `unknown_profile`.
    """

    config: Config
    profiles: Profiles
    matches: Matches
    leaderboards: Leaderboards
    distributions: Distributions
    bans: Bans
    items: Items
    stats: Stats
    webhooks: Webhooks

    def __init__(
        self,
        api_key: str | NotGiven | None = NOT_GIVEN,
        *,
        base_url: str | None = None,
        timeout: Timeout = DEFAULT_TIMEOUT,
        max_retries: int = DEFAULT_MAX_RETRIES,
        max_retry_delay: float = DEFAULT_MAX_RETRY_DELAY,
        headers: Mapping[str, str] | None = None,
        http_client: httpx.Client | None = None,
        config_cache: bool | ConfigCacheOptions = False,
    ) -> None:
        """Create a client.

        Args:
            api_key: The application's API key, secret or publishable, the one positional argument. Left out, it is
                read from `STATSCC_API_KEY`. Pass `None` to send no key, for a client used only to verify webhooks,
                the one thing that works without a key.
            base_url: Defaults to `STATSCC_BASE_URL`, then `https://api.stats.cc/siege`.
            timeout: Seconds each attempt may take before it is abandoned and retried, or an `httpx.Timeout`.
            max_retries: Retries of a 429 or 5xx response, a timeout or a connection failure.
            max_retry_delay: Longest `Retry-After` in seconds the client waits out. A longer one raises at once.
            headers: Headers sent with every request.
            http_client: An `httpx.Client` to send requests with, for proxies, transports or connection limits.
                The client closes it only when it created it.
            config_cache: Turns on the cache behind `config.cached()`, with the defaults for `True` or the options
                given. Off by default.
        """
        options = cache_options(config_cache)
        self._owns_http = http_client is None
        self._owns_cache = True
        self._http = http_client if http_client is not None else httpx.Client()
        self._state = ResponseState()
        self._config_cache = None if options is None else SyncConfigCache(options)
        self._wire(_resolve_settings(api_key, base_url, timeout, max_retries, max_retry_delay, headers))

    def _wire(self, settings: Settings) -> None:
        self._settings = settings
        self._transport = SyncTransport(self._http, settings, self._state)
        self.config = Config(self._transport, self._config_cache)
        self.profiles = Profiles(self._transport)
        self.matches = Matches(self._transport)
        self.leaderboards = Leaderboards(self._transport)
        self.distributions = Distributions(self._transport)
        self.bans = Bans(self._transport)
        self.items = Items(self._transport)
        self.stats = Stats(self._transport)
        self.webhooks = Webhooks(self._transport)

    def close(self) -> None:
        """Stop the config's background refresh and close the connection pool, each when this client started it."""
        if self._owns_cache and self._config_cache is not None:
            self._config_cache.stop_background_refreshes()

        if self._owns_http:
            self._http.close()

    def __enter__(self) -> Self:
        return self

    def __exit__(
        self,
        exc_type: type[BaseException] | None,
        exc: BaseException | None,
        traceback: TracebackType | None,
    ) -> None:
        self.close()


class AsyncStatsCC(_BaseClient):
    """The stats.cc Siege API client for asyncio, with the same resources and methods as `StatsCC`.

    ```python
    from statscc import AsyncStatsCC

    async with AsyncStatsCC("scc_...") as client:
        profile = await client.profiles.get_by_username("pc", "Nordwind")
    ```

    `Nordwind` is a placeholder for a real player's username: one that matches no profile raises `NotFoundError` with
    kind `unknown_profile`.
    """

    config: AsyncConfig
    profiles: AsyncProfiles
    matches: AsyncMatches
    leaderboards: AsyncLeaderboards
    distributions: AsyncDistributions
    bans: AsyncBans
    items: AsyncItems
    stats: AsyncStats
    webhooks: AsyncWebhooks

    def __init__(
        self,
        api_key: str | NotGiven | None = NOT_GIVEN,
        *,
        base_url: str | None = None,
        timeout: Timeout = DEFAULT_TIMEOUT,
        max_retries: int = DEFAULT_MAX_RETRIES,
        max_retry_delay: float = DEFAULT_MAX_RETRY_DELAY,
        headers: Mapping[str, str] | None = None,
        http_client: httpx.AsyncClient | None = None,
        config_cache: bool | ConfigCacheOptions = False,
    ) -> None:
        """Create a client. The options are those of `StatsCC`, with an `httpx.AsyncClient` as `http_client`."""
        options = cache_options(config_cache)
        self._owns_http = http_client is None
        self._owns_cache = True
        self._http = http_client if http_client is not None else httpx.AsyncClient()
        self._state = ResponseState()
        self._config_cache = None if options is None else AsyncConfigCache(options)
        self._wire(_resolve_settings(api_key, base_url, timeout, max_retries, max_retry_delay, headers))

    def _wire(self, settings: Settings) -> None:
        self._settings = settings
        self._transport = AsyncTransport(self._http, settings, self._state)
        self.config = AsyncConfig(self._transport, self._config_cache)
        self.profiles = AsyncProfiles(self._transport)
        self.matches = AsyncMatches(self._transport)
        self.leaderboards = AsyncLeaderboards(self._transport)
        self.distributions = AsyncDistributions(self._transport)
        self.bans = AsyncBans(self._transport)
        self.items = AsyncItems(self._transport)
        self.stats = AsyncStats(self._transport)
        self.webhooks = AsyncWebhooks(self._transport)

    async def close(self) -> None:
        """Stop the config's background refresh and close the connection pool, each when this client started it."""
        if self._owns_cache and self._config_cache is not None:
            await self._config_cache.stop_background_refreshes()

        if self._owns_http:
            await self._http.aclose()

    async def __aenter__(self) -> Self:
        return self

    async def __aexit__(
        self,
        exc_type: type[BaseException] | None,
        exc: BaseException | None,
        traceback: TracebackType | None,
    ) -> None:
        await self.close()


def _resolve_settings(
    api_key: str | NotGiven | None,
    base_url: str | None,
    timeout: Timeout,
    max_retries: int,
    max_retry_delay: float,
    headers: Mapping[str, str] | None,
) -> Settings:
    """Fill in what the options left out from the environment and the defaults."""
    return Settings(
        api_key=_env("STATSCC_API_KEY") if isinstance(api_key, NotGiven) else api_key,
        base_url=base_url or _env("STATSCC_BASE_URL") or DEFAULT_BASE_URL,
        timeout=timeout,
        max_retries=max_retries,
        max_retry_delay=max_retry_delay,
        headers=dict(headers or {}),
    )


def _env(name: str) -> str | None:
    value = os.environ.get(name, "").strip()
    return value or None
