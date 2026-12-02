"""The `config` resource: the game concepts every other response refers to by slug, and the client's cache of them."""

from __future__ import annotations

from functools import cached_property

from .._config_cache import AsyncBackgroundRefresh, AsyncConfigCache, BackgroundRefresh, SyncConfigCache
from .._exceptions import StatsCCError
from .._models import parse
from .._resource import AsyncAPIResource, SyncAPIResource, async_with_response, with_response
from .._transport import AsyncTransport, SyncTransport
from .._types import RequestOptions
from ..types.config import SiegeConfig
from ..types.siege import ConfigEntity, ConfigObjectsEntity

__all__ = ["AsyncConfig", "AsyncConfigWithResponse", "Config", "ConfigWithResponse"]


_CACHE_OFF = "The config cache is off. Build the client with config_cache=True to use it"


class Config(SyncAPIResource):
    """Game concepts every other response refers to by slug: seasons, ranks, operators, maps, modes, platforms."""

    def __init__(self, transport: SyncTransport, cache: SyncConfigCache | None) -> None:
        super().__init__(transport)
        self._cache = cache

    def get(self, *, locale: str | None = None, options: RequestOptions | None = None) -> ConfigEntity:
        """`GET /v2/config`: every slug other responses use, with display strings.

        Takes a key with any scopes, and is never rate limited or counted.

        `locale` is a Ubisoft locale code such as `fr` for the `display` strings, falling back to English.
        """
        raw = self._request("GET", "/v2/config", headers={"x-locale": locale}, options=options)
        return parse(ConfigEntity, raw.data)

    def objects(self, *, locale: str | None = None, options: RequestOptions | None = None) -> ConfigObjectsEntity:
        """`GET /v2/config/objects`: every weapon and gadget, keyed by game id.

        Takes a key with any scopes and is rate limited. A key it may not take, such as a revoked application's, raises
        `PermissionDeniedError`.
        """
        raw = self._request("GET", "/v2/config/objects", headers={"x-locale": locale}, options=options)
        return parse(ConfigObjectsEntity, raw.data)

    def cached(self) -> SiegeConfig:
        """The config from the client's cache, fetched on the first call and again once older than `refresh_interval`.

        Callers that ask while a fetch runs wait for it. When a refetch fails, the old copy is returned and the error
        goes to `on_refresh_error`. With no copy yet, the error is raised. Raises `StatsCCError` when the client was
        built without `config_cache`.
        """
        cache = self._require_cache()
        return cache.cached(lambda: self.get(locale=cache.options.locale))

    def refresh(self) -> SiegeConfig:
        """Fetch the config into the client's cache now, joining a fetch already in flight, and raise when it fails."""
        cache = self._require_cache()
        return cache.refresh(lambda: self.get(locale=cache.options.locale))

    def start_background_refresh(self) -> BackgroundRefresh:
        """Refresh the cached config every `refresh_interval` on a daemon thread, until stopped or the client closes.

        Fetches at once when there is no copy yet, and passes each failure to `on_refresh_error`.
        """
        cache = self._require_cache()
        return cache.start_background_refresh(lambda: self.get(locale=cache.options.locale))

    @cached_property
    def with_response(self) -> ConfigWithResponse:
        """The same methods, returning the body together with the response's metadata."""
        return ConfigWithResponse(self)

    def _require_cache(self) -> SyncConfigCache:
        if self._cache is None:
            raise StatsCCError(_CACHE_OFF)
        return self._cache


class AsyncConfig(AsyncAPIResource):
    """Game concepts every other response refers to by slug: seasons, ranks, operators, maps, modes, platforms."""

    def __init__(self, transport: AsyncTransport, cache: AsyncConfigCache | None) -> None:
        super().__init__(transport)
        self._cache = cache

    async def get(self, *, locale: str | None = None, options: RequestOptions | None = None) -> ConfigEntity:
        """`GET /v2/config`: every slug other responses use, with display strings.

        Takes a key with any scopes, and is never rate limited or counted.

        `locale` is a Ubisoft locale code such as `fr` for the `display` strings, falling back to English.
        """
        raw = await self._request("GET", "/v2/config", headers={"x-locale": locale}, options=options)
        return parse(ConfigEntity, raw.data)

    async def objects(self, *, locale: str | None = None, options: RequestOptions | None = None) -> ConfigObjectsEntity:
        """`GET /v2/config/objects`: every weapon and gadget, keyed by game id.

        Takes a key with any scopes and is rate limited. A key it may not take, such as a revoked application's, raises
        `PermissionDeniedError`.
        """
        raw = await self._request("GET", "/v2/config/objects", headers={"x-locale": locale}, options=options)
        return parse(ConfigObjectsEntity, raw.data)

    async def cached(self) -> SiegeConfig:
        """The config from the client's cache, fetched on the first call and again once older than `refresh_interval`.

        Callers that ask while a fetch runs wait for it. When a refetch fails, the old copy is returned and the error
        goes to `on_refresh_error`. With no copy yet, the error is raised. Raises `StatsCCError` when the client was
        built without `config_cache`.
        """
        cache = self._require_cache()
        return await cache.cached(lambda: self.get(locale=cache.options.locale))

    async def refresh(self) -> SiegeConfig:
        """Fetch the config into the client's cache now, joining a fetch already in flight, and raise when it fails."""
        cache = self._require_cache()
        return await cache.refresh(lambda: self.get(locale=cache.options.locale))

    def start_background_refresh(self) -> AsyncBackgroundRefresh:
        """Refresh the cached config every `refresh_interval` in a task, until stopped or the client closes.

        Call it inside a running event loop. Fetches at once when there is no copy yet, and passes each failure to
        `on_refresh_error`.
        """
        cache = self._require_cache()
        return cache.start_background_refresh(lambda: self.get(locale=cache.options.locale))

    @cached_property
    def with_response(self) -> AsyncConfigWithResponse:
        """The same methods, returning the body together with the response's metadata."""
        return AsyncConfigWithResponse(self)

    def _require_cache(self) -> AsyncConfigCache:
        if self._cache is None:
            raise StatsCCError(_CACHE_OFF)
        return self._cache


class ConfigWithResponse:
    """`Config` methods that return an `APIResponse`."""

    def __init__(self, config: Config) -> None:
        self.get = with_response(config.get)
        self.objects = with_response(config.objects)


class AsyncConfigWithResponse:
    """`AsyncConfig` methods that return an `APIResponse`."""

    def __init__(self, config: AsyncConfig) -> None:
        self.get = async_with_response(config.get)
        self.objects = async_with_response(config.objects)
