# statscc

The Python SDK for the [stats.cc](https://stats.cc) Rainbow Six Siege API: a sync client and an asyncio client with the
same surface, typed models generated from the API's OpenAPI document, typed errors, automatic retries, pagination and
webhook verification.

## Install

```sh
pip install statscc
```

Python 3.11 or newer. The client runs on [httpx](https://www.python-httpx.org) and returns
[pydantic](https://docs.pydantic.dev) models.

## Quickstart

```python
from statscc import StatsCC

client = StatsCC("scc_...")

profile = client.profiles.get_by_username("pc", "Nordwind")
print(profile.username, profile.level)

for match in client.profiles.list_matches(profile.id, season="system-override"):
    print(match.id, match.map, match.scores)
```

The same with asyncio:

```python
import asyncio

from statscc import AsyncStatsCC


async def main() -> None:
    async with AsyncStatsCC("scc_...") as client:
        profile = await client.profiles.get_by_username("pc", "Nordwind")
        async for match in client.profiles.list_matches(profile.id):
            print(match.id)


asyncio.run(main())
```

Get an API key from the [developer dashboard](https://developers.stats.cc). Every route needs one, and only webhook
verification works without it.

## Configuration

```python
client = StatsCC(
    "scc_...",
    timeout=10.0,
    max_retries=4,
    max_retry_delay=30.0,
    headers={"x-team": "bots"},
)
```

| Option            | Default                                                                                         |
| ----------------- | ----------------------------------------------------------------------------------------------- |
| `api_key`         | `STATSCC_API_KEY`, or none. Pass `None` to send no key whatever the environment says            |
| `base_url`        | `STATSCC_BASE_URL`, then `https://api.stats.cc/siege`                                           |
| `timeout`         | 30 seconds per attempt, a timed-out attempt being retried. Takes an `httpx.Timeout` too         |
| `max_retries`     | 2                                                                                               |
| `max_retry_delay` | 60 seconds: a longer `Retry-After` raises at once                                               |
| `headers`         | none                                                                                            |
| `http_client`     | a new `httpx.Client` (`httpx.AsyncClient` for `AsyncStatsCC`), for proxies or custom transports |

The API key is the first positional argument, a secret key or a publishable one (`scc_pub_...`), and every other option
is a keyword argument. Leave the key out and the client reads `STATSCC_API_KEY`, so `StatsCC()` and
`StatsCC(timeout=10.0)` both take it from the environment. `AsyncStatsCC` takes the same arguments.

Use the client as a context manager, or call `close()` (`await client.close()` for async), to release its connections. A
client you pass as `http_client` stays open.

`with_options` returns a copy with some options changed, sharing the connection pool:

```python
fast = client.with_options(timeout=3.0, max_retries=0)
fast.config.get()
```

## Resources

One method per API operation, grouped by resource. Path parameters are positional. Query parameters and bodies are
keyword arguments with the API's own `snake_case` names, typed from the OpenAPI document.

| Resource               | Methods                                                                                                                                                                                              |
| ---------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `client.config`        | `get`, `objects`                                                                                                                                                                                     |
| `client.profiles`      | `get`, `get_by_username`, `get_by_vanity`, `search`, `batch`, `get_summary`, `list_matches`, `list_encounters`, `list_maps`, `list_operators`, `list_datacenters`, `list_sessions`, `request_update` |
| `client.matches`       | `get`, `batch`, `list_recent`                                                                                                                                                                        |
| `client.leaderboards`  | `get_ranked`, `get_standard`, `get_level`, `get_mode`, `get_playlist`                                                                                                                                |
| `client.distributions` | `get_ranks`                                                                                                                                                                                          |
| `client.bans`          | `get_timeline`                                                                                                                                                                                       |
| `client.items`         | `search`, `get`                                                                                                                                                                                      |
| `client.webhooks`      | `list`, `verify`, `verify_signature`, and `profiles.list`, `profiles.add`, `profiles.remove`                                                                                                         |

```python
profiles = client.profiles.batch(profile_ids=["f67508fb-fd32-414e-8c8c-e1dff7b2eb92"])
results = client.profiles.search(username="nordwind", platform="pc", limit=5)
config = client.config.get(locale="fr")
timeline = client.bans.get_timeline(interval="day")
client.profiles.request_update("f67508fb-fd32-414e-8c8c-e1dff7b2eb92")
```

Every route needs an API key: a request without one raises `AuthenticationError`, and a key without the scope a route
needs raises `MissingScopeError`. Config takes a key with any scopes and never counts against the quota.
`config.objects` is rate limited, and a key it may not take, such as a revoked application's, raises
`PermissionDeniedError`.

A list parameter, such as `tags`, is sent once per item, so `tags=["Y8S3,Y8S4", "rarity_legendary"]` asks for legendary
items from either season.

Responses are pydantic models from `statscc.types`, such as `FullProfileEntity` and `MatchDetailsEntity`. Slugs in them
resolve against `client.config.get()`. A field the API adds before the SDK knows it lands in the model's `model_extra`,
and a value outside the document, such as a new enum member, is kept as sent rather than refused.

## Per-request options

Every method takes `options` to override the client's timeout, retries or headers for one call:

```python
client.profiles.get(
    "f67508fb-fd32-414e-8c8c-e1dff7b2eb92",
    options={"timeout": 5.0, "max_retries": 0, "headers": {"x-app-version": "1.4.0"}},
)
```

To cancel an async call, cancel its task: `asyncio.timeout()` and `task.cancel()` stop the request and any retry still
to come.

## Errors

Every error the SDK raises is a `StatsCCError`. A response outside 2xx raises an `APIError` carrying `status`, `kind`,
`message`, `request_id`, `headers`, `body`, `rate_limit` and `quota`, as the most specific subclass:

| Class                   | Status and kind                           |
| ----------------------- | ----------------------------------------- |
| `BadRequestError`       | 400                                       |
| `ValidationError`       | 400 `validation_failure`, with `issues`   |
| `AuthenticationError`   | 401                                       |
| `PermissionDeniedError` | 403                                       |
| `MissingScopeError`     | 403 `missing_scope`                       |
| `NotFoundError`         | 404, such as `unknown_webhook`            |
| `ConflictError`         | 409, such as `subscription_limit_reached` |
| `RateLimitError`        | 429 `rate_limited`, with `retry_after`    |
| `QuotaExceededError`    | 429 `quota_exceeded`, with `retry_after`  |
| `InternalServerError`   | 5xx, such as `503 timeout`                |

Any other status, such as `413 payload_too_large`, raises a plain `APIError`. A request that gets no response raises
`APIConnectionError`, or `APITimeoutError`, its subclass, when it timed out.

A `403 profile_not_allowed` means the application is restricted to certain profiles and the request reached another. A
sandbox application always is: it reads only its test profiles, at most 5, added in the developer dashboard. Under any
such restriction `profiles.search` finds only the listed profiles, and `matches.list_recent` is refused.

```python
import statscc

try:
    client.profiles.get(profile_id)
except statscc.NotFoundError as error:
    print("no such profile", error.kind)
except statscc.QuotaExceededError as error:
    print("quota spent, resets in", error.retry_after, "seconds")
except statscc.MissingScopeError:
    print("the key needs the profiles scope")
except statscc.APIError as error:
    print(error.status, error.kind, error.message, error.request_id)
```

Quote `request_id` in a support request. It is `req_` and a ULID, such as `req_01jcq7w8zk5m3n4p6r8t0v2x4z`, the same
value the response's `x-request-id` header carries.

## Retries

The client retries a `429 rate_limited`, any 5xx, a timeout and a connection failure, up to `max_retries` times. It
waits the `Retry-After` the API sent, as seconds or an HTTP date, and otherwise backs off 0.5 s, 1 s, 2 s and so on up
to 8 s, jittered down by up to a quarter. A `Retry-After` longer than `max_retry_delay` raises at once. A
`429 quota_exceeded` is never retried, since it lasts until the quota resets, `error.retry_after` seconds from now.

The API answers `503 timeout` to a request it could not finish in 10 seconds, well inside the client's `timeout`, and
the client retries it like any 5xx. A request answered with a 5xx or a 429 is not charged against the quota, so a retry
costs only when it succeeds.

```python
client = StatsCC(max_retries=5, max_retry_delay=120.0)
client.matches.get(match_id, options={"max_retries": 0})
```

## Rate limits and quota

`client.last_response` holds the latest response's `status`, `request_id`, `rate_limit` (`limit`, `remaining`, `reset`
in seconds) and `quota` (`limit`, `remaining`, `reset_at`), each `None` when the response did not carry it:

```python
client.profiles.get(profile_id)
meta = client.last_response
if meta and meta.quota and meta.quota.remaining < 100:
    print("quota nearly spent, resets at", meta.quota.reset_at)
```

With calls in flight at once, read the state of one call with `with_response`, which returns an `APIResponse` of the
body and its response:

```python
result = client.profiles.with_response.get(profile_id)
print(result.data.username, result.response.request_id, result.response.rate_limit)
```

## Pagination

List operations return a page. `page.data` is the page's body and `page.items` the entries on it. Iterating the page
walks every item across pages, fetching the next page as the previous one runs out:

```python
page = client.leaderboards.get_ranked(stat="rp", platform="pc")
print(page.data.pagination.total_items)

for entry in page:
    print(entry)

for page in client.items.search(name="black ice").iter_pages():
    print(len(page.items), page.response.request_id)

next_page = page.get_next_page()  # None on the last page
```

With `AsyncStatsCC`, `await` a list call for its first page, or `async for` over it for every item:

```python
async with AsyncStatsCC() as client:
    first = await client.items.search(name="black ice")
    async for item in client.items.search(name="black ice"):
        print(item.name)
```

Items and leaderboards advance `page` until `pagination.total_pages`. Match history passes the last match's id as
`before` and stops at a page shorter than `limit` (20 by default). Webhook subscriptions follow `next_cursor` until it
is `None`, sending no `cursor` for the first page.

## Webhooks

### Verifying requests

`verify` checks a webhook request's Standard Webhooks signature and returns the typed event, `MatchEndedEvent` or
`ProfileUpdatedEvent`, or `UnknownWebhookEvent` for a type this version does not know yet. Pass the raw body as
received, before any JSON parsing, the request headers, and the endpoint's signing secret. It needs no API key and makes
no request.

```python
from collections.abc import Mapping

import statscc

client = statscc.StatsCC(None)


def receive(body: bytes, headers: Mapping[str, str]) -> int:
    """Handle one webhook request and return the status to answer it with."""
    try:
        event = client.webhooks.verify(body, headers, "whsec_...")
    except statscc.WebhookVerificationError:
        return 400

    if isinstance(event, statscc.MatchEndedEvent):
        for player in event.data.profiles:
            print(player.profile_id, player.result, player.kills, player.deaths)
    elif isinstance(event, statscc.ProfileUpdatedEvent):
        print(event.data.username, event.data.level)  # level is None while the game has reported none
    else:
        print("an event this version does not know", event.type)
    return 204
```

Call it from any framework with the raw body: `receive(await request.body(), request.headers)` in FastAPI or Starlette,
`receive(request.get_data(), request.headers)` in Flask, `receive(request.body, request.headers)` in Django.

The same function stands alone as `statscc.verify_webhook`, and takes any headers object with `items()`, such as Flask's
or Django's, or a list of pairs. It refuses a request missing `webhook-id`, `webhook-timestamp` or `webhook-signature`,
one whose timestamp is more than `tolerance` seconds (300 by default) from now, and one no signature matches. While
rolling a secret, pass both, and a request verifies when any signature matches any secret:

```python
event = statscc.verify_webhook(body, headers, [new_secret, old_secret], tolerance=600)
```

`verify_signature` runs the same checks without parsing the body, and returns the body as bytes. Answer with a 2xx
quickly and do slow work afterwards: a request that fails or takes longer than 10 s is retried with the same `event.id`,
so use it to skip duplicates. It is `evt_` and a ULID, such as `evt_01jcq7w8zk5m3n4p6r8t0v2x4z`, and the `webhook-id`
header carries the same value.

### Subscribing profiles

An endpoint receives events for the profiles subscribed to it. Subscribe players as your bot meets them, with a secret
key holding the `webhooks` scope:

```python
for endpoint in client.webhooks.list():
    print(endpoint.id, endpoint.url, endpoint.events, endpoint.subscriptions)

added = client.webhooks.profiles.add(endpoint_id, profile_ids=[profile_id])
print(added.added, added.already_subscribed)

for subscription in client.webhooks.profiles.list(endpoint_id):
    print(subscription.profile_id, subscription.created_at)

client.webhooks.profiles.remove(endpoint_id, profile_ids=[profile_id])
```

`add` and `remove` take 1 to 100 ids a call. `add` raises `ConflictError` with kind `subscription_limit_reached`, adding
none, when the application's cap would be passed. An endpoint the application does not own raises `NotFoundError` with
kind `unknown_webhook`.

An endpoint's id is `wh_` and a ULID, such as `wh_01jcq7w8zk5m3n4p6r8t0v2x4z`, typed `WebhookId`. Anything else raises a
`ValidationError` whose issue has kind `invalid_id`.

## Types

`statscc.types` holds a model per schema of the OpenAPI document, under its OpenAPI name such as `WebhookEntity`, a
`TypedDict` per operation's parameters, and the webhook event types. A field the document lists values for is typed as
that `Literal`, so a `match` over it can be exhaustive, and a value the API adds later is kept as the string it sent.
The package ships `py.typed`, and passes mypy and pyright in strict mode.

Ids are strings. The ones the developer platform hands out are a prefix and a 26-character ULID, and each has a named
alias in `statscc.types`: `RequestId` (`req_`), `WebhookId` (`wh_`) and `WebhookEventId` (`evt_`). Profile and match ids
are UUIDs.

## Development

The package uses [uv](https://docs.astral.sh/uv/). From `packages/python`, these are the commands CI runs:

```sh
uv sync                                         # set up, as `uv sync --locked` in CI
uv run python scripts/generate.py               # regenerate the models from openapi/siege.json, `--check` to compare
uv run ruff check --fix && uv run ruff format   # fix what the linter and formatter can
uv run ruff check && uv run ruff format --check
uv run mypy && uv run pyright
uv run pytest
```

`types/siege.py` and `types/params.py` are generated and never edited by hand: CI fails when they are stale. The webhook
event bodies in `types/webhooks.py` are written by hand, since the OpenAPI document describes the API's routes, not the
requests stats.cc sends. Tests answer with the document's examples and with responses captured from the API, in
`tests/fixtures`, and every Python sample in this README runs in `tests/test_readme.py`. The style the code follows is
`.agents/rules/python-style.md` at the repo root.

## License

[MIT](LICENSE)
