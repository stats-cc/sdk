"""The `config` resource: the game concepts every other response refers to by slug."""

from __future__ import annotations

from functools import cached_property

from .._models import parse
from .._resource import AsyncAPIResource, SyncAPIResource, async_with_response, with_response
from .._types import RequestOptions
from ..types.siege import ConfigEntity, ConfigObjectsEntity

__all__ = ["AsyncConfig", "AsyncConfigWithResponse", "Config", "ConfigWithResponse"]


class Config(SyncAPIResource):
    """Game concepts every other response refers to by slug: seasons, ranks, operators, maps, modes, platforms."""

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

    @cached_property
    def with_response(self) -> ConfigWithResponse:
        """The same methods, returning the body together with the response's metadata."""
        return ConfigWithResponse(self)


class AsyncConfig(AsyncAPIResource):
    """Game concepts every other response refers to by slug: seasons, ranks, operators, maps, modes, platforms."""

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

    @cached_property
    def with_response(self) -> AsyncConfigWithResponse:
        """The same methods, returning the body together with the response's metadata."""
        return AsyncConfigWithResponse(self)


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
