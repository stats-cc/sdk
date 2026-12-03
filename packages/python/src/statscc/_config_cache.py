"""Keeping one `GET /v2/config` response in memory, refetched when it grows stale or on a timer.

Both caches share `_CacheState`, which holds the copy and decides what a call returns. They differ only in the lock
and in awaiting the fetch: a `threading.Lock` for `StatsCC` and an `asyncio.Lock` for `AsyncStatsCC`.
"""

from __future__ import annotations

import asyncio
import logging
import threading
from collections.abc import Awaitable, Callable
from dataclasses import dataclass
from datetime import UTC, datetime, timedelta
from types import TracebackType
from typing import Self

from ._exceptions import StatsCCError
from .types.config import SiegeConfig
from .types.siege import ConfigEntity

DEFAULT_REFRESH_INTERVAL = 3600.0
"""Seconds a cached config is served before the next call refetches it."""

RETRY_AFTER_FAILURE = 60.0
"""Seconds `cached()` keeps serving a stale copy after a failed fetch before it tries again."""

_log = logging.getLogger("statscc")

_Outcome = SiegeConfig | StatsCCError
"""How a fetch ended: the new copy, or the error it failed with."""


@dataclass(frozen=True)
class ConfigCacheOptions:
    """How a client caches `GET /v2/config`, passed as `config_cache` when the client is built.

    Raises `ValueError` for a `refresh_interval` that is not a positive number of seconds.
    """

    refresh_interval: float = DEFAULT_REFRESH_INTERVAL
    """Seconds a copy is served before `cached()` refetches it, and the period of background refresh."""

    locale: str | None = None
    """The Ubisoft locale code the `display` strings are fetched in, such as `fr`. `None` means English."""

    now: Callable[[], datetime] | None = None
    """The clock a copy's age is read from, returning an aware datetime. `None` means the system clock."""

    on_refresh_error: Callable[[StatsCCError], None] | None = None
    """Called with the error when a stale copy is served because its refetch failed, and on each failed background
    refresh. After a failure, `cached()` serves the stale copy for a minute before it fetches again."""

    def __post_init__(self) -> None:
        if self.refresh_interval <= 0:
            raise ValueError("refresh_interval must be a positive number of seconds")


class _CacheState:
    """The copy, its age, and the outcome of the latest fetch."""

    def __init__(self, options: ConfigCacheOptions) -> None:
        self.options = options
        self.copy: SiegeConfig | None = None
        self.fetches = 0
        """Fetches finished so far, so a caller that waited for the lock can tell one ran meanwhile."""

        self.latest: _Outcome | None = None
        """How the latest fetch ended, for every caller that waited for it."""

        self.reported: StatsCCError | None = None
        """The failure last passed to `on_refresh_error`, so a fetch that several callers saw fail is reported once."""

        self.failed_at: datetime | None = None
        """When the latest fetch failed, or `None` when it succeeded."""

    def servable_copy(self) -> SiegeConfig | None:
        """The copy, unless there is none yet or it is stale, a stale one being served within a minute of a failure."""
        copy = self.copy
        if copy is None:
            return None

        now = self.now()
        if now - copy.fetched_at <= timedelta(seconds=self.options.refresh_interval):
            return copy
        if self.failed_at is not None and now - self.failed_at < timedelta(seconds=RETRY_AFTER_FAILURE):
            return copy
        return None

    def now(self) -> datetime:
        return self.options.now() if self.options.now is not None else datetime.now(UTC)

    def settle(self, result: ConfigEntity | StatsCCError) -> _Outcome:
        """Record how a fetch ended: a new copy, or the error that left the old one in place."""
        if isinstance(result, StatsCCError):
            self.latest = result
            self.failed_at = self.now()
        else:
            self.copy = SiegeConfig(data=result, fetched_at=self.now())
            self.latest = self.copy
            self.failed_at = None

        self.fetches += 1
        return self.latest

    def joined(self, seen: int) -> _Outcome | None:
        """How the fetch that finished after a caller read `fetches` as `seen` ended, or `None` when none did."""
        return self.latest if self.fetches != seen else None

    def serve(self, outcome: _Outcome, *, ran: bool, stale: SiegeConfig | None) -> SiegeConfig:
        """What `cached()` returns after a fetch: the new copy, else the stale one, else the fetch's error.

        A stale copy served in place of a failed fetch reports the error once, from the caller that ran the fetch.
        """
        if isinstance(outcome, SiegeConfig):
            return outcome

        if stale is None:
            raise outcome

        if ran:
            self.report(outcome)
        return stale

    def report(self, error: StatsCCError) -> None:
        """Pass a failed refresh to `on_refresh_error`, once however many callers saw it fail."""
        if error is self.reported:
            return

        self.reported = error
        _log.debug("config refresh failed", extra={"err": error})

        if self.options.on_refresh_error is not None:
            self.options.on_refresh_error(error)


class SyncConfigCache:
    """The config cache of a `StatsCC` client, shared with every copy `with_options` makes."""

    def __init__(self, options: ConfigCacheOptions) -> None:
        self.options = options
        self._state = _CacheState(options)
        self._lock = threading.Lock()
        self._background: set[BackgroundRefresh] = set()

    def cached(self, fetch: Callable[[], ConfigEntity]) -> SiegeConfig:
        """The copy, fetched first when there is none or it is stale, unless a fetch failed less than a minute ago."""
        seen = self._state.fetches
        copy = self._state.servable_copy()

        if copy is not None:
            return copy

        stale = self._state.copy
        outcome, ran = self._fetch_once(fetch, seen)
        return self._state.serve(outcome, ran=ran, stale=stale)

    def refresh(self, fetch: Callable[[], ConfigEntity]) -> SiegeConfig:
        """A new copy, joining a fetch already in flight."""
        outcome, _ = self._fetch_once(fetch, self._state.fetches)

        if isinstance(outcome, StatsCCError):
            raise outcome
        return outcome

    def start_background_refresh(self, fetch: Callable[[], ConfigEntity]) -> BackgroundRefresh:
        """Refresh the copy every `refresh_interval` on a daemon thread."""
        refresh = BackgroundRefresh(self, fetch)
        self._background.add(refresh)
        return refresh

    def stop_background_refreshes(self) -> None:
        """Stop every background refresh this cache started."""
        for refresh in list(self._background):
            refresh.stop()

    def has_copy(self) -> bool:
        return self._state.copy is not None

    def report(self, error: StatsCCError) -> None:
        self._state.report(error)

    def forget(self, refresh: BackgroundRefresh) -> None:
        self._background.discard(refresh)

    def _fetch_once(self, fetch: Callable[[], ConfigEntity], seen: int) -> tuple[_Outcome, bool]:
        """Fetch, or take the outcome of the fetch that finished while this caller waited, and say which."""
        with self._lock:
            joined = self._state.joined(seen)

            if joined is not None:
                return joined, False

            try:
                result: ConfigEntity | StatsCCError = fetch()
            except StatsCCError as error:
                result = error

            return self._state.settle(result), True


class AsyncConfigCache:
    """The config cache of an `AsyncStatsCC` client, shared with every copy `with_options` makes."""

    def __init__(self, options: ConfigCacheOptions) -> None:
        self.options = options
        self._state = _CacheState(options)
        self._lock = asyncio.Lock()
        self._background: set[AsyncBackgroundRefresh] = set()

    async def cached(self, fetch: Callable[[], Awaitable[ConfigEntity]]) -> SiegeConfig:
        """The copy, fetched first when there is none or it is stale, unless a fetch failed less than a minute ago."""
        seen = self._state.fetches
        copy = self._state.servable_copy()

        if copy is not None:
            return copy

        stale = self._state.copy
        outcome, ran = await self._fetch_once(fetch, seen)
        return self._state.serve(outcome, ran=ran, stale=stale)

    async def refresh(self, fetch: Callable[[], Awaitable[ConfigEntity]]) -> SiegeConfig:
        """A new copy, joining a fetch already in flight."""
        outcome, _ = await self._fetch_once(fetch, self._state.fetches)

        if isinstance(outcome, StatsCCError):
            raise outcome
        return outcome

    def start_background_refresh(self, fetch: Callable[[], Awaitable[ConfigEntity]]) -> AsyncBackgroundRefresh:
        """Refresh the copy every `refresh_interval` in a task on the running event loop."""
        refresh = AsyncBackgroundRefresh(self, fetch)
        self._background.add(refresh)
        return refresh

    async def stop_background_refreshes(self) -> None:
        """Stop every background refresh this cache started."""
        for refresh in list(self._background):
            await refresh.stop()

    def has_copy(self) -> bool:
        return self._state.copy is not None

    def report(self, error: StatsCCError) -> None:
        self._state.report(error)

    def forget(self, refresh: AsyncBackgroundRefresh) -> None:
        self._background.discard(refresh)

    async def _fetch_once(self, fetch: Callable[[], Awaitable[ConfigEntity]], seen: int) -> tuple[_Outcome, bool]:
        """Fetch, or take the outcome of the fetch that finished while this caller waited, and say which."""
        async with self._lock:
            joined = self._state.joined(seen)

            if joined is not None:
                return joined, False

            try:
                result: ConfigEntity | StatsCCError = await fetch()
            except StatsCCError as error:
                result = error

            return self._state.settle(result), True


class BackgroundRefresh:
    """Refreshes a client's cached config every `refresh_interval` on a daemon thread, until stopped.

    Use it as a context manager, or call `stop()`. Closing the client stops it too. A daemon thread never keeps the
    process alive.
    """

    def __init__(self, cache: SyncConfigCache, fetch: Callable[[], ConfigEntity]) -> None:
        self._cache = cache
        self._fetch = fetch
        self._stopping = threading.Event()
        self._thread = threading.Thread(target=self._run, name="statscc-config-refresh", daemon=True)
        self._thread.start()

    def stop(self) -> None:
        """Stop refreshing, waiting for a refresh in flight unless called from inside it, as from `on_refresh_error`."""
        self._stopping.set()
        self._cache.forget(self)

        if threading.current_thread() is not self._thread:
            self._thread.join()

    def _run(self) -> None:
        """Fetch at once when there is no copy yet, then every `refresh_interval`."""
        if not self._cache.has_copy():
            self._refresh()

        while not self._stopping.wait(self._cache.options.refresh_interval):
            self._refresh()

    def _refresh(self) -> None:
        try:
            self._cache.refresh(self._fetch)
        except StatsCCError as error:
            self._cache.report(error)

    def __enter__(self) -> Self:
        return self

    def __exit__(
        self,
        exc_type: type[BaseException] | None,
        exc: BaseException | None,
        traceback: TracebackType | None,
    ) -> None:
        self.stop()


class AsyncBackgroundRefresh:
    """Refreshes a client's cached config every `refresh_interval` in a task on the event loop, until stopped.

    Use it with `async with`, or `await stop()`. Closing the client stops it too, and so does the end of the loop.
    """

    def __init__(self, cache: AsyncConfigCache, fetch: Callable[[], Awaitable[ConfigEntity]]) -> None:
        self._cache = cache
        self._fetch = fetch
        self._task = asyncio.get_running_loop().create_task(self._run(), name="statscc-config-refresh")

    async def stop(self) -> None:
        """Stop refreshing, cancelling a refresh in flight."""
        self._cache.forget(self)
        self._task.cancel()
        await asyncio.wait([self._task])

    async def _run(self) -> None:
        """Fetch at once when there is no copy yet, then every `refresh_interval`."""
        if not self._cache.has_copy():
            await self._refresh()

        while True:
            await asyncio.sleep(self._cache.options.refresh_interval)
            await self._refresh()

    async def _refresh(self) -> None:
        try:
            await self._cache.refresh(self._fetch)
        except StatsCCError as error:
            self._cache.report(error)

    async def __aenter__(self) -> Self:
        return self

    async def __aexit__(
        self,
        exc_type: type[BaseException] | None,
        exc: BaseException | None,
        traceback: TracebackType | None,
    ) -> None:
        await self.stop()


def cache_options(config_cache: bool | ConfigCacheOptions) -> ConfigCacheOptions | None:
    """The options a client's `config_cache` argument turns the cache on with, or `None` when it is off."""
    if isinstance(config_cache, ConfigCacheOptions):
        return config_cache
    return ConfigCacheOptions() if config_cache else None
