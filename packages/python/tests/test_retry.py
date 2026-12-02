"""Which failures are retried, how long each wait is, and when the client gives up."""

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
from statscc._response import parse_retry_after
from statscc._retry import backoff

from .conftest import Sleeps
from .document import example_body, example_error
from .helpers import FakeAPI, captured, json_response


def config_response() -> httpx.Response:
    return json_response(example_body("get_config"))


def test_retries_a_429_after_retry_after_and_returns_the_success(sleeps: Sleeps) -> None:
    api = FakeAPI([captured("rate-limited", retry_after="2"), config_response()])
    config = api.client().config.get()
    assert config.seasons
    assert len(api.requests) == 2
    assert sleeps.calls == [2.0]


def test_retries_5xx_up_to_max_retries_then_raises_the_last_error(sleeps: Sleeps) -> None:
    api = FakeAPI([example_error("get_ban_timeline", 503), example_error("get_ban_timeline", 500), httpx.Response(502)])
    with pytest.raises(InternalServerError) as caught:
        api.client(max_retries=2).config.get()
    assert caught.value.status == 502
    assert len(api.requests) == 3
    assert len(sleeps.calls) == 2


def test_backs_off_without_retry_after(sleeps: Sleeps) -> None:
    api = FakeAPI([example_error("get_ban_timeline", 500), example_error("get_ban_timeline", 500), config_response()])
    api.client(max_retries=2).config.get()
    first, second = sleeps.calls
    assert 0.375 <= first <= 0.5
    assert 0.75 <= second <= 1.0


def test_honors_a_per_request_max_retries(sleeps: Sleeps) -> None:
    api = FakeAPI([example_error("get_ban_timeline", 503), config_response()])
    with pytest.raises(InternalServerError):
        api.client().config.get(options={"max_retries": 0})
    assert len(api.requests) == 1
    assert sleeps.calls == []


def test_never_retries_quota_exceeded(sleeps: Sleeps) -> None:
    api = FakeAPI([captured("quota-exceeded"), config_response()])
    with pytest.raises(QuotaExceededError):
        api.client().config.get()
    assert len(api.requests) == 1
    assert sleeps.calls == []


@pytest.mark.usefixtures("sleeps")
def test_never_retries_a_4xx_other_than_429() -> None:
    api = FakeAPI([captured("unknown-profile-with-quota"), config_response()])
    with pytest.raises(NotFoundError):
        api.client().config.get()
    assert len(api.requests) == 1


def test_raises_at_once_when_retry_after_is_longer_than_max_retry_delay(sleeps: Sleeps) -> None:
    api = FakeAPI([captured("rate-limited", retry_after="120"), config_response()])
    with pytest.raises(RateLimitError) as caught:
        api.client(max_retry_delay=60).config.get()
    assert caught.value.retry_after == 120
    assert len(api.requests) == 1
    assert sleeps.calls == []


@pytest.mark.usefixtures("sleeps")
def test_backs_off_after_a_5xx_without_retry_after_whatever_max_retry_delay_says() -> None:
    api = FakeAPI([httpx.Response(500), config_response()])
    api.client(max_retry_delay=0.1).config.get()
    assert len(api.requests) == 2


def test_retries_a_connection_failure(sleeps: Sleeps) -> None:
    def answer(request: httpx.Request) -> httpx.Response:
        if len(api.requests) == 1:
            raise httpx.ConnectError("refused", request=request)
        return config_response()

    api = FakeAPI(answer)
    api.client().config.get()
    assert len(api.requests) == 2
    assert len(sleeps.calls) == 1


@pytest.mark.usefixtures("sleeps")
def test_retries_a_timed_out_attempt_then_raises_api_timeout_error() -> None:
    def answer(request: httpx.Request) -> httpx.Response:
        raise httpx.ReadTimeout("slow", request=request)

    api = FakeAPI(answer)
    with pytest.raises(APITimeoutError) as caught:
        api.client(max_retries=1).config.get()
    assert isinstance(caught.value, APIConnectionError)
    assert isinstance(caught.value.__cause__, httpx.ReadTimeout)
    assert len(api.requests) == 2


def test_raises_api_connection_error_once_retries_run_out() -> None:
    def answer(request: httpx.Request) -> httpx.Response:
        raise httpx.ConnectError("refused", request=request)

    with pytest.raises(APIConnectionError) as caught:
        FakeAPI(answer).client(max_retries=0).config.get()
    assert not isinstance(caught.value, APITimeoutError)


@pytest.mark.usefixtures("sleeps")
def test_updates_last_response_on_every_attempt() -> None:
    api = FakeAPI([captured("rate-limited"), json_response(example_body("get_config"), {"x-request-id": "second"})])
    client = api.client()
    client.config.get()
    assert client.last_response is not None
    assert client.last_response.request_id == "second"


async def test_async_retries_and_waits_retry_after(sleeps: Sleeps) -> None:
    api = FakeAPI([captured("rate-limited", retry_after="3"), config_response()])
    config = await api.async_client().config.get()
    assert config.seasons
    assert sleeps.calls == [3.0]


@pytest.mark.usefixtures("sleeps")
async def test_async_never_retries_quota_exceeded() -> None:
    api = FakeAPI([captured("quota-exceeded"), config_response()])
    with pytest.raises(QuotaExceededError):
        await api.async_client().config.get()
    assert len(api.requests) == 1


@pytest.mark.usefixtures("sleeps")
async def test_async_retries_a_timeout() -> None:
    def answer(request: httpx.Request) -> httpx.Response:
        if len(api.requests) == 1:
            raise httpx.ConnectTimeout("slow", request=request)
        return config_response()

    api = FakeAPI(answer)
    await api.async_client().config.get()
    assert len(api.requests) == 2


def test_backoff_doubles_from_half_a_second_to_8_and_jitters_down_by_at_most_a_quarter() -> None:
    assert backoff(1, lambda: 0.0) == 0.5
    assert backoff(2, lambda: 0.0) == 1.0
    assert backoff(10, lambda: 0.0) == 8.0
    assert backoff(1, lambda: 1.0) == 0.375


def test_parses_retry_after_as_seconds_or_an_http_date() -> None:
    now = datetime(2026, 11, 12, 20, 0, 0, tzinfo=UTC).timestamp()
    later = format_datetime(datetime(2026, 11, 12, 20, 0, 5, tzinfo=UTC), usegmt=True)
    earlier = format_datetime(datetime(2026, 11, 12, 19, 0, 0, tzinfo=UTC), usegmt=True)
    assert parse_retry_after(httpx.Headers({"retry-after": "7"}), now) == 7
    assert parse_retry_after(httpx.Headers({"retry-after": "1.5"}), now) == 1.5
    assert parse_retry_after(httpx.Headers({"retry-after": later}), now) == 5
    assert parse_retry_after(httpx.Headers({"retry-after": "Thu, 12 Nov 2026 20:00:05 -0000"}), now) == 5
    assert parse_retry_after(httpx.Headers({"retry-after": earlier}), now) == 0
    assert parse_retry_after(httpx.Headers({"retry-after": "soon"}), now) is None
    assert parse_retry_after(httpx.Headers({"retry-after": "-3"}), now) == 0
    assert parse_retry_after(httpx.Headers(), now) is None
