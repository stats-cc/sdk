"""The client's options, environment variables, headers, response state and lifecycle."""

from __future__ import annotations

from datetime import UTC, datetime
from importlib.metadata import version

import httpx
import pytest

from statscc import AsyncStatsCC, Quota, RateLimit, StatsCC, StatsCCError, __version__
from statscc._resource import AsyncAPIResource, SyncAPIResource

from .document import example_body
from .helpers import FakeAPI, captured, json_response

PROFILE = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92"


def config() -> httpx.Response:
    return json_response(example_body("get_config"))


def with_state(operation: str) -> httpx.Response:
    """The operation's documented body under the rate-limit and quota headers of a captured response."""
    state = captured("unknown-profile-with-quota").headers
    return json_response(example_body(operation), dict(state))


def test_version_matches_the_package_metadata() -> None:
    assert version("statscc") == __version__


def test_reads_the_key_and_base_url_from_the_environment(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("STATSCC_API_KEY", "scc_env")
    monkeypatch.setenv("STATSCC_BASE_URL", "https://siege.example.com/")
    api = FakeAPI(lambda _: config())
    client = StatsCC(http_client=httpx.Client(transport=api.transport))
    client.config.get()
    assert str(api.last.url) == "https://siege.example.com/v2/config"
    assert api.last.headers["x-api-key"] == "scc_env"


def test_defaults_to_production_and_no_key(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("STATSCC_API_KEY", raising=False)
    monkeypatch.delenv("STATSCC_BASE_URL", raising=False)
    client = StatsCC()
    assert client.base_url == "https://api.stats.cc/siege"
    assert client.api_key is None


def test_sends_the_positional_key_over_the_environments(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("STATSCC_API_KEY", "scc_env")
    api = FakeAPI(lambda _: config())
    StatsCC("scc_pub_test", http_client=httpx.Client(transport=api.transport)).config.get()
    assert api.last.headers["x-api-key"] == "scc_pub_test"
    assert AsyncStatsCC("scc_pub_test").api_key == "scc_pub_test"


def test_sends_no_key_when_the_key_is_none_whatever_the_environment_says(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("STATSCC_API_KEY", "scc_env")
    api = FakeAPI(lambda _: config())
    api.client(None).config.get()
    assert "x-api-key" not in api.last.headers


def test_merges_client_resource_and_request_headers_later_ones_winning() -> None:
    api = FakeAPI(lambda _: config())
    client = api.client(headers={"X-Team": "a", "x-locale": "de"})
    client.config.get(locale="fr", options={"headers": {"x-team": "b", "x-drop": None}})
    headers = api.last.headers
    assert headers["x-team"] == "b"
    assert headers["x-locale"] == "fr"
    assert headers["accept"] == "application/json"
    assert headers["user-agent"] == f"stats-cc-sdk-python/{__version__}"
    assert "x-drop" not in headers


def test_passes_the_timeout_to_each_attempt() -> None:
    api = FakeAPI(lambda _: config())
    client = api.client(timeout=12.0)
    client.config.get()
    assert api.last.extensions["timeout"] == httpx.Timeout(12.0).as_dict()
    client.config.get(options={"timeout": httpx.Timeout(3.0, connect=1.0)})
    assert api.last.extensions["timeout"] == httpx.Timeout(3.0, connect=1.0).as_dict()


def test_exposes_request_id_rate_limit_and_quota_of_the_last_response() -> None:
    api = FakeAPI(lambda _: with_state("get_profile"))
    client = api.client()
    before = client.last_response
    client.profiles.get(PROFILE)
    meta = client.last_response
    assert before is None
    assert meta is not None
    assert meta.status == 200
    assert meta.request_id == "req_01m8stqre95p3ftn0h2p0k2wp7"
    assert meta.rate_limit == RateLimit(limit=2, remaining=0, reset=1)
    assert meta.quota == Quota(limit=250, remaining=152, reset_at=datetime(2026, 12, 2, tzinfo=UTC))


def test_reports_no_rate_limit_or_quota_when_the_headers_are_absent() -> None:
    client = FakeAPI(lambda _: config()).client()
    result = client.config.with_response.get()
    assert result.response.rate_limit is None
    assert result.response.quota is None
    assert result.response.request_id is None


def test_with_response_gives_the_body_and_its_response() -> None:
    profile = example_body("get_profile")
    api = FakeAPI(lambda _: json_response(profile, {"x-request-id": "req_01jcq7w8zk5m3n4p6r8t0v2x4y"}))
    result = api.client().profiles.with_response.get(PROFILE, increment_views=False)
    assert result.data.username == profile["username"]
    assert result.response.request_id == "req_01jcq7w8zk5m3n4p6r8t0v2x4y"
    assert result.response.headers["content-type"] == "application/json"
    assert api.last.url.params["increment_views"] == "false"


def test_with_response_on_a_204() -> None:
    client = FakeAPI(lambda _: httpx.Response(204, headers={"x-request-id": "req_01jcq7w8zk5m3n4p6r8t0v2x4y"})).client()
    result = client.profiles.with_response.request_update(PROFILE)
    assert result.data is None
    assert result.response.status == 204
    assert result.response.request_id == "req_01jcq7w8zk5m3n4p6r8t0v2x4y"


async def test_async_with_response_and_last_response() -> None:
    api = FakeAPI(lambda _: with_state("get_recent_matches"))
    client = api.async_client()
    result = await client.matches.with_response.list_recent()
    assert result.data[0].id == example_body("get_recent_matches")[0]["id"]
    assert result.response.quota is not None
    assert client.last_response is result.response


def test_every_resource_has_with_response() -> None:
    api = FakeAPI(lambda _: config())

    for client in (api.client(), api.async_client()):
        assert_with_response_on_every_resource(client)


def assert_with_response_on_every_resource(client: StatsCC | AsyncStatsCC) -> None:
    resources = [value for value in vars(client).values() if isinstance(value, SyncAPIResource | AsyncAPIResource)]
    resources.append(client.webhooks.profiles)
    assert len(resources) == 10
    assert [type(r).__name__ for r in resources if not hasattr(r, "with_response")] == []


def test_with_response_on_a_list_gives_the_first_page_and_its_response() -> None:
    api = FakeAPI(lambda _: with_state("get_ranked_leaderboard"))
    result = api.client().leaderboards.with_response.get_ranked(stat="rp", platform="pc")
    assert result.data.items[0].position == example_body("get_ranked_leaderboard")["entries"][0]["position"]
    assert result.response.quota is not None


def test_with_options_copies_the_client_and_shares_its_pool() -> None:
    api = FakeAPI(lambda _: config())
    client = api.client(headers={"x-team": "a"})
    copy = client.with_options(api_key=None, max_retries=0, headers={"x-extra": "1"})
    copy.config.get()
    assert "x-api-key" not in api.last.headers
    assert api.last.headers["x-team"] == "a"
    assert api.last.headers["x-extra"] == "1"
    assert client.api_key == "scc_test"
    assert copy.last_response is client.last_response


def test_closes_only_the_pool_it_created() -> None:
    http = httpx.Client()
    with StatsCC(http_client=http):
        pass
    assert not http.is_closed
    with StatsCC() as client:
        pass
    with pytest.raises(RuntimeError, match="closed"):
        client.config.get()


async def test_async_client_closes_its_pool() -> None:
    async with AsyncStatsCC() as client:
        pass
    with pytest.raises(RuntimeError, match="closed"):
        await client.config.get()


def test_returns_non_json_success_bodies_as_text_and_refuses_broken_json() -> None:
    text = FakeAPI(lambda _: httpx.Response(200, text="plain", headers={"content-type": "text/plain"})).client()
    result: object = text.config.get()
    assert result == "plain"
    broken = FakeAPI(lambda _: httpx.Response(200, text="{", headers={"content-type": "application/json"})).client()
    with pytest.raises(StatsCCError, match="not JSON"):
        broken.config.get()
