"""The config cache: one fetch for many calls, staleness by a fixed clock, single flight, and background refresh."""

from __future__ import annotations

import asyncio
import threading
from datetime import UTC, datetime, timedelta

import httpx
import pytest

from statscc import APIError, AsyncStatsCC, ConfigCacheOptions, StatsCCError
from statscc._config_cache import _CacheState
from statscc.types import SeasonSlug

from .document import example_body, example_error
from .helpers import FakeAPI, json_response

START = datetime(2026, 12, 2, 12, 0, tzinfo=UTC)
WAIT = 5.0
"""Seconds a test waits for a background thread or task before failing, never reached when the cache works."""


class Clock:
    """A clock a test moves by hand, for `ConfigCacheOptions.now`."""

    def __init__(self) -> None:
        self.current = START

    def __call__(self) -> datetime:
        return self.current

    def advance(self, seconds: float) -> None:
        self.current += timedelta(seconds=seconds)


def config() -> httpx.Response:
    return json_response(example_body("get_config"))


def failure() -> httpx.Response:
    return example_error("get_config_objects", 403)


def test_the_cache_is_off_unless_the_client_turns_it_on() -> None:
    client = FakeAPI([]).client()
    with pytest.raises(StatsCCError, match="config cache is off"):
        client.config.cached()
    with pytest.raises(StatsCCError, match="config cache is off"):
        client.config.refresh()
    with pytest.raises(StatsCCError, match="config cache is off"):
        client.config.start_background_refresh()


def test_the_refresh_interval_must_be_positive() -> None:
    with pytest.raises(ValueError, match="refresh_interval"):
        ConfigCacheOptions(refresh_interval=0)


def test_cached_fetches_once_and_then_serves_the_copy() -> None:
    api = FakeAPI(lambda _: config())
    client = api.client(config_cache=ConfigCacheOptions(now=Clock()))
    first = client.config.cached()

    assert client.config.cached() is first
    assert client.config.cached() is first
    assert len(api.requests) == 1
    assert first.fetched_at == START
    assert first.data.constants.slugs.current_season == SeasonSlug("system-override")


def test_cached_refetches_once_the_copy_is_older_than_the_interval() -> None:
    clock = Clock()
    api = FakeAPI(lambda _: config())
    client = api.client(config_cache=ConfigCacheOptions(refresh_interval=60, now=clock))
    first = client.config.cached()
    clock.advance(60)

    assert client.config.cached() is first

    clock.advance(1)
    second = client.config.cached()

    assert second is not first
    assert second.fetched_at == START + timedelta(seconds=61)
    assert len(api.requests) == 2


def test_a_failed_refetch_serves_the_old_copy_and_reports_the_error() -> None:
    clock = Clock()
    errors: list[StatsCCError] = []
    api = FakeAPI([config(), failure()])
    options = ConfigCacheOptions(refresh_interval=60, now=clock, on_refresh_error=errors.append)
    client = api.client(config_cache=options)
    first = client.config.cached()
    clock.advance(61)

    assert client.config.cached() is first
    assert [error.status for error in errors if isinstance(error, APIError)] == [403]


def test_a_failed_refetch_waits_a_minute_before_trying_again() -> None:
    clock = Clock()
    errors: list[StatsCCError] = []
    api = FakeAPI([config(), failure(), failure(), config()])
    options = ConfigCacheOptions(refresh_interval=60, now=clock, on_refresh_error=errors.append)
    client = api.client(config_cache=options)
    first = client.config.cached()
    clock.advance(61)

    assert client.config.cached() is first
    clock.advance(59.999)
    assert client.config.cached() is first
    assert len(api.requests) == 2

    clock.advance(0.001)
    assert client.config.cached() is first
    clock.advance(60)

    assert client.config.cached() is not first
    assert len(api.requests) == 4
    assert len(errors) == 2


def test_a_failed_fetch_is_reported_once_however_many_callers_saw_it() -> None:
    errors: list[StatsCCError] = []
    state = _CacheState(ConfigCacheOptions(on_refresh_error=errors.append))
    first, second = StatsCCError("first"), StatsCCError("second")

    for error in (first, first, second, second):
        state.report(error)

    assert errors == [first, second]


def test_cached_raises_when_there_is_no_copy_to_fall_back_on() -> None:
    errors: list[StatsCCError] = []
    client = FakeAPI([failure()]).client(config_cache=ConfigCacheOptions(on_refresh_error=errors.append))
    with pytest.raises(StatsCCError, match="403"):
        client.config.cached()
    assert errors == []


def test_refresh_always_fetches_and_raises_the_fetch_error() -> None:
    api = FakeAPI([config(), config(), failure()])
    client = api.client(config_cache=True)
    first = client.config.cached()
    second = client.config.refresh()

    assert second is not first
    assert client.config.cached() is second

    with pytest.raises(StatsCCError, match="403"):
        client.config.refresh()

    assert client.config.cached() is second


def test_the_cache_fetches_in_its_locale_and_otherwise_in_english() -> None:
    api = FakeAPI(lambda _: config())
    api.client(config_cache=ConfigCacheOptions(locale="fr")).config.cached()

    assert api.last.headers["x-locale"] == "fr"

    api.client(headers={"x-locale": "de"}, config_cache=True).config.cached()

    assert "x-locale" not in api.last.headers


def test_a_copy_made_with_options_shares_the_cache() -> None:
    api = FakeAPI(lambda _: config())
    client = api.client(config_cache=True)
    first = client.config.cached()

    assert client.with_options(timeout=3.0).config.cached() is first
    assert len(api.requests) == 1


def test_concurrent_callers_wait_for_one_fetch() -> None:
    release = threading.Event()

    def answer(_: httpx.Request) -> httpx.Response:
        release.wait(WAIT)
        return config()

    api = FakeAPI(answer)
    client = api.client(config_cache=True)
    results: list[object] = []
    threads = [threading.Thread(target=lambda: results.append(client.config.cached())) for _ in range(4)]

    for thread in threads:
        thread.start()

    release.set()

    for thread in threads:
        thread.join(WAIT)

    assert len(api.requests) == 1
    assert len(results) == 4
    assert all(result is results[0] for result in results)


def test_background_refresh_fetches_at_once_and_stops_when_told() -> None:
    fetched = threading.Event()

    def answer(_: httpx.Request) -> httpx.Response:
        fetched.set()
        return config()

    client = FakeAPI(answer).client(config_cache=True)

    with client.config.start_background_refresh():
        assert fetched.wait(WAIT)

    assert client.config.cached().data.constants.slugs.current_season == "system-override"


def test_background_refresh_repeats_every_interval_and_reports_each_failure() -> None:
    errors: list[StatsCCError] = []
    reported = threading.Event()

    def on_refresh_error(error: StatsCCError) -> None:
        errors.append(error)
        if len(errors) == 2:
            reported.set()

    client = FakeAPI(lambda _: failure()).client(
        max_retries=0, config_cache=ConfigCacheOptions(refresh_interval=0.01, on_refresh_error=on_refresh_error)
    )

    refresh = client.config.start_background_refresh()

    assert reported.wait(WAIT)

    refresh.stop()

    assert all(isinstance(error, StatsCCError) for error in errors)


def test_closing_the_client_stops_its_background_refresh() -> None:
    client = FakeAPI(lambda _: config()).client(config_cache=True)
    client.config.start_background_refresh()
    client.close()

    assert not [thread for thread in threading.enumerate() if thread.name == "statscc-config-refresh"]


async def test_async_cached_fetches_once_and_refetches_once_stale() -> None:
    clock = Clock()
    api = FakeAPI(lambda _: config())
    client = api.async_client(config_cache=ConfigCacheOptions(refresh_interval=60, now=clock))
    first = await client.config.cached()

    assert await client.config.cached() is first
    assert len(api.requests) == 1

    clock.advance(61)

    assert await client.config.cached() is not first
    assert len(api.requests) == 2


async def test_async_failed_refetch_serves_the_old_copy_and_reports_the_error() -> None:
    clock = Clock()
    errors: list[StatsCCError] = []
    options = ConfigCacheOptions(refresh_interval=60, now=clock, on_refresh_error=errors.append)
    client = FakeAPI([config(), failure()]).async_client(config_cache=options)
    first = await client.config.cached()
    clock.advance(61)

    assert await client.config.cached() is first
    assert len(errors) == 1

    with pytest.raises(StatsCCError, match="config cache is off"):
        await FakeAPI([]).async_client().config.refresh()


async def test_async_concurrent_callers_wait_for_one_fetch() -> None:
    release = asyncio.Event()
    requests: list[httpx.Request] = []

    async def answer(request: httpx.Request) -> httpx.Response:
        requests.append(request)
        await release.wait()
        return config()

    client = AsyncStatsCC(
        "scc_test", http_client=httpx.AsyncClient(transport=httpx.MockTransport(answer)), config_cache=True
    )

    callers = asyncio.gather(*(client.config.cached() for _ in range(4)))
    await asyncio.sleep(0)
    release.set()
    results = await asyncio.wait_for(callers, WAIT)

    assert len(requests) == 1
    assert all(result is results[0] for result in results)


async def test_async_background_refresh_repeats_and_stops_with_the_client() -> None:
    fetched = asyncio.Event()
    count = 0

    def answer(_: httpx.Request) -> httpx.Response:
        nonlocal count
        count += 1
        if count == 3:
            fetched.set()
        return config()

    client = FakeAPI(answer).async_client(config_cache=ConfigCacheOptions(refresh_interval=0.01))
    async with client.config.start_background_refresh():
        await asyncio.wait_for(fetched.wait(), WAIT)

    client.config.start_background_refresh()
    await client.close()

    assert not [task for task in asyncio.all_tasks() if task.get_name() == "statscc-config-refresh"]
