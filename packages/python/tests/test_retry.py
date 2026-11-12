from __future__ import annotations

from datetime import UTC, datetime
from email.utils import format_datetime

import httpx
import pytest

from statscc import (
    APIConnectionError,
    APITimeoutError,
    InternalServerError,
    NotFoundError,
    QuotaExceededError,
    RateLimitError,
)
from statscc._retry import is_retryable_status, parse_retry_after, retry_delay

from .helpers import MockAPI, api_error, json_response, record_sleeps


def test_retries_a_429_after_retry_after_and_returns_the_success() -> None:
    api = MockAPI([api_error(429, "rate_limited", {"retry-after": "2"}), json_response({"ok": 1})])
    client = api.client()
    sleeps = record_sleeps(client)
    assert client.config.get().model_extra == {"ok": 1}
    assert len(api.requests) == 2
    assert sleeps.calls == [2.0]


def test_retries_5xx_up_to_max_retries_then_raises_the_last_error() -> None:
    api = MockAPI([api_error(503, "overloaded"), api_error(500, "internal"), api_error(502, "internal", x="last")])
    client = api.client(max_retries=2)
    record_sleeps(client)
    with pytest.raises(InternalServerError) as caught:
        client.config.get()
    assert caught.value.status == 502
    assert len(api.requests) == 3


def test_honors_a_per_request_max_retries() -> None:
    api = MockAPI([api_error(503, "overloaded"), json_response({})])
    client = api.client()
    with pytest.raises(InternalServerError):
        client.config.get(options={"max_retries": 0})
    assert len(api.requests) == 1


def test_never_retries_quota_exceeded() -> None:
    api = MockAPI([api_error(429, "quota_exceeded", {"retry-after": "1"}), json_response({})])
    with pytest.raises(QuotaExceededError):
        api.client().config.get()
    assert len(api.requests) == 1


def test_never_retries_a_4xx_other_than_429() -> None:
    api = MockAPI([api_error(404, "unknown_profile"), json_response({})])
    with pytest.raises(NotFoundError):
        api.client().config.get()
    assert len(api.requests) == 1


def test_raises_at_once_when_retry_after_is_longer_than_max_retry_delay() -> None:
    api = MockAPI([api_error(429, "rate_limited", {"retry-after": "120"}), json_response({})])
    client = api.client(max_retry_delay=60)
    sleeps = record_sleeps(client)
    with pytest.raises(RateLimitError) as caught:
        client.config.get()
    assert caught.value.retry_after == 120
    assert len(api.requests) == 1
    assert sleeps.calls == []


def test_backs_off_exponentially_without_retry_after(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr("statscc._retry.random.random", lambda: 0.0)
    api = MockAPI([api_error(500, "internal"), api_error(500, "internal"), json_response({})])
    client = api.client(max_retries=2)
    sleeps = record_sleeps(client)
    client.config.get()
    assert sleeps.calls == [0.5, 1.0]


def test_retries_a_connection_failure() -> None:
    calls = 0

    def answer(request: httpx.Request) -> httpx.Response:
        nonlocal calls
        calls += 1
        if calls == 1:
            raise httpx.ConnectError("refused", request=request)
        return json_response({})

    client = MockAPI(answer).client()
    record_sleeps(client)
    client.config.get()
    assert calls == 2


def test_retries_a_timed_out_attempt_then_raises_api_timeout_error() -> None:
    def answer(request: httpx.Request) -> httpx.Response:
        raise httpx.ReadTimeout("slow", request=request)

    api = MockAPI(answer)
    client = api.client(max_retries=1)
    sleeps = record_sleeps(client)
    with pytest.raises(APITimeoutError) as caught:
        client.config.get()
    assert isinstance(caught.value, APIConnectionError)
    assert isinstance(caught.value.__cause__, httpx.ReadTimeout)
    assert len(api.requests) == 2
    assert len(sleeps.calls) == 1


def test_raises_api_connection_error_once_retries_run_out() -> None:
    def answer(request: httpx.Request) -> httpx.Response:
        raise httpx.ConnectError("refused", request=request)

    with pytest.raises(APIConnectionError) as caught:
        MockAPI(answer).client(max_retries=0).config.get()
    assert not isinstance(caught.value, APITimeoutError)


def test_updates_last_response_on_every_attempt() -> None:
    api = MockAPI(
        [
            api_error(503, "overloaded", {"retry-after": "0", "x-request-id": "first"}),
            json_response({}, headers={"x-request-id": "second"}),
        ]
    )
    client = api.client()
    client.config.get()
    assert client.last_response is not None
    assert client.last_response.request_id == "second"


async def test_async_retries_and_waits_retry_after() -> None:
    api = MockAPI([api_error(429, "rate_limited", {"retry-after": "3"}), json_response({"ok": 1})])
    client = api.async_client()
    sleeps = record_sleeps(client)
    config = await client.config.get()
    assert config.model_extra == {"ok": 1}
    assert sleeps.calls == [3.0]


async def test_async_never_retries_quota_exceeded() -> None:
    api = MockAPI([api_error(429, "quota_exceeded", {"retry-after": "1"}), json_response({})])
    with pytest.raises(QuotaExceededError):
        await api.async_client().config.get()
    assert len(api.requests) == 1


async def test_async_retries_a_timeout() -> None:
    calls = 0

    def answer(request: httpx.Request) -> httpx.Response:
        nonlocal calls
        calls += 1
        if calls == 1:
            raise httpx.ConnectTimeout("slow", request=request)
        return json_response({})

    client = MockAPI(answer).async_client()
    record_sleeps(client)
    await client.config.get()
    assert calls == 2


def test_classifies_statuses() -> None:
    assert is_retryable_status(429, "rate_limited")
    assert not is_retryable_status(429, "quota_exceeded")
    assert is_retryable_status(500, None)
    assert is_retryable_status(503, "overloaded")
    assert is_retryable_status(503, "timeout")
    assert not is_retryable_status(404, "unknown_profile")
    assert not is_retryable_status(409, "profile_update_too_soon")


def test_parses_retry_after_as_seconds_or_an_http_date() -> None:
    now = datetime(2026, 11, 12, 20, 0, 0, tzinfo=UTC).timestamp()
    later = format_datetime(datetime(2026, 11, 12, 20, 0, 5, tzinfo=UTC), usegmt=True)
    earlier = format_datetime(datetime(2026, 11, 12, 19, 0, 0, tzinfo=UTC), usegmt=True)
    assert parse_retry_after(httpx.Headers({"retry-after": "7"}), now) == 7
    assert parse_retry_after(httpx.Headers({"retry-after": "1.5"}), now) == 1.5
    assert parse_retry_after(httpx.Headers({"retry-after": later}), now) == 5
    assert parse_retry_after(httpx.Headers({"retry-after": earlier}), now) == 0
    assert parse_retry_after(httpx.Headers({"retry-after": "soon"}), now) is None
    assert parse_retry_after(httpx.Headers({"retry-after": "-3"}), now) == 0
    assert parse_retry_after(httpx.Headers(), now) is None


def test_caps_backoff_at_8_seconds_and_jitters_down_by_at_most_a_quarter() -> None:
    assert retry_delay(1, None, lambda: 0.0) == 0.5
    assert retry_delay(2, None, lambda: 0.0) == 1.0
    assert retry_delay(10, None, lambda: 0.0) == 8.0
    assert retry_delay(1, None, lambda: 1.0) == 0.375
    assert retry_delay(1, httpx.Headers({"retry-after": "4"}), lambda: 0.0) == 4.0
