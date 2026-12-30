# statscc

The Python SDK for the [stats.cc](https://stats.cc) Rainbow Six Siege API. It has a sync client and an asyncio client
with the same methods, typed models generated from the API's OpenAPI document, typed errors and slugs, retries,
pagination, a config cache and webhook verification.

## Install

```sh
pip install statscc
```

It needs Python 3.11 or newer, and runs on [httpx](https://www.python-httpx.org) and
[pydantic](https://docs.pydantic.dev).

## Quickstart

```python
from itertools import islice

from statscc import StatsCC

client = StatsCC("scc_...")

profile = client.profiles.get_by_username("pc", "Nordwind")
print(profile.username, profile.level)

# Iterating fetches the season's matches a page at a time, each page a request, so stop after 10
for match in islice(client.profiles.list_matches(profile.id, season="vital-signal"), 10):
    print(match.id, match.map, match.scores)
```

`Nordwind` is a placeholder: replace it with a real player's username, or the lookup raises `NotFoundError` with kind
`unknown_profile`.

The same with asyncio:

```python
import asyncio

from statscc import AsyncStatsCC


async def main() -> None:
    async with AsyncStatsCC("scc_...") as client:
        profile = await client.profiles.get_by_username("pc", "Nordwind")
        # One page of 10. `async for` over list_matches would fetch every page of the history, each one a request
        page = await client.profiles.list_matches(profile.id, limit=10)
        for match in page.items:
            print(match.id)


asyncio.run(main())
```

Get an API key from the [developer dashboard](https://developers.stats.cc) and send it on every request. For now the API
still answers a request without a key, limited per address and with none of an application's limits, but it will answer
401 (`AuthenticationError`) once keys are required. Webhook verification needs no key.

## Configuration

The API key is the one positional argument, a secret key or a publishable one (`scc_pub_...`). Every other option is a
keyword argument, and `AsyncStatsCC` takes the same ones.

```python
client = StatsCC("scc_...", timeout=10.0, max_retries=4, headers={"x-team": "bots"})
```

| Option            | Default                                                                                  |
| ----------------- | ---------------------------------------------------------------------------------------- |
| `api_key`         | `STATSCC_API_KEY`, or no key. Pass `None` to send no key whatever the environment says   |
| `base_url`        | `STATSCC_BASE_URL`, then `https://api.stats.cc/siege`                                    |
| `timeout`         | 30 seconds per attempt, and a timed-out attempt is retried. Takes an `httpx.Timeout` too |
| `max_retries`     | 2                                                                                        |
| `max_retry_delay` | 60 seconds: a longer `Retry-After` raises at once                                        |
| `headers`         | none                                                                                     |
| `http_client`     | a new `httpx.Client` (`httpx.AsyncClient` for `AsyncStatsCC`), for proxies or transports |
| `config_cache`    | off, see [the config cache](#the-config-cache)                                           |

Use the client in a `with` block, or call `close()` (`await client.close()` for async), to release its connections. A
client you pass as `http_client` stays open. `with_options` returns a copy with some options changed, sharing the
connection pool and the config cache:

```python
fast = client.with_options(timeout=3.0, max_retries=0)
fast.config.get()
```

## Resources

One method per API operation, grouped by resource. Path parameters are positional. Query parameters and bodies are
keyword arguments with the API's own `snake_case` names.

| Resource               | Methods                                                                                                                                                                                                                                       |
| ---------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `client.config`        | `get`, `objects`, and `cached`, `refresh`, `start_background_refresh` for the cache                                                                                                                                                           |
| `client.profiles`      | `get`, `get_by_username`, `get_by_vanity`, `search`, `batch`, `get_summary`, `list_matches`, `list_encounters`, `list_maps`, `list_operators`, `list_datacenters`, `list_sessions`, `get_wrapped`, `list_wrapped_platforms`, `request_update` |
| `client.matches`       | `get`, `batch`, `list_recent`                                                                                                                                                                                                                 |
| `client.leaderboards`  | `get_ranked`, `get_level`, `get_mode`, `get_playlist`                                                                                                                                                                                         |
| `client.distributions` | `get_ranks`, `get_wrapped`                                                                                                                                                                                                                    |
| `client.bans`          | `get_timeline`                                                                                                                                                                                                                                |
| `client.items`         | `search`, `get`                                                                                                                                                                                                                               |
| `client.stats`         | `get`                                                                                                                                                                                                                                         |
| `client.webhooks`      | `list`, `verify`, `verify_signature`, and `profiles.list`, `profiles.add`, `profiles.remove`                                                                                                                                                  |

```python
profiles = client.profiles.batch(profile_ids=["f67508fb-fd32-414e-8c8c-e1dff7b2eb92"])
results = client.profiles.search(username="nordwind", platform="pc", limit=5)
timeline = client.bans.get_timeline(interval="day")
client.profiles.request_update("f67508fb-fd32-414e-8c8c-e1dff7b2eb92")
```

An unknown, revoked or expired key raises `AuthenticationError`, and a key without the scope a route needs
`MissingScopeError`. The config routes take a key with any scopes, and `config.get` never counts against the quota. A
list parameter, such as `tags`, is sent once per item, so `tags=["Y8S3,Y8S4", "rarity_legendary"]` asks for legendary
items from either season.

## Config and slugs

Every response names seasons, ranks, maps, operators and other game concepts by slug, and `GET /v2/config` says what
each slug means. `client.config.get()` fetches it on every call. Turn on the cache to keep one copy in memory instead:

```python
from statscc import ConfigCacheOptions, RankSlug, StatsCC

client = StatsCC("scc_...", config_cache=ConfigCacheOptions(refresh_interval=900))

config = client.config.cached()
rank = config.rank(RankSlug("v7-gold-ii"))
if rank:
    print(rank.display, config.rank_tier(rank.tier))
```

`cached()` fetches the config on the first call, then serves the same copy until it is older than `refresh_interval`.
Callers that ask while a fetch runs wait for that fetch. When a refetch fails, `cached()` returns the old copy, passes
the error to `on_refresh_error`, and serves the old copy for a minute before it fetches again. `refresh()` fetches at
once and raises when the fetch fails. `config_cache=True` turns the cache on with the defaults:

| `ConfigCacheOptions` | Default                                                                       |
| -------------------- | ----------------------------------------------------------------------------- |
| `refresh_interval`   | 3600 seconds                                                                  |
| `locale`             | English. A Ubisoft locale code, such as `fr`, for the `display` strings       |
| `now`                | the system clock. A function returning an aware `datetime`, such as in a test |
| `on_refresh_error`   | none. Called with each `StatsCCError` a refresh hits                          |

To keep the copy fresh without waiting on a refetch, start a background refresh. It fetches every `refresh_interval`
until it is stopped or the client is closed, on a daemon thread for `StatsCC` and in a task for `AsyncStatsCC`:

```python
with client.config.start_background_refresh():
    print(client.config.cached().data.constants.slugs.current_season)
```

```python
import asyncio

from statscc import AsyncStatsCC


async def main() -> None:
    async with AsyncStatsCC("scc_...", config_cache=True) as client, client.config.start_background_refresh():
        config = await client.config.cached()
        print(config.data.constants.slugs.current_season)


asyncio.run(main())
```

Each kind of slug has its own type, such as `SeasonSlug`, `RankSlug` and `MapSlug`, and every response field that holds
a slug has that type. A config lookup takes only its own kind, so mypy and pyright refuse a `PlatformSlug` where a
`MapSlug` belongs. A parameter takes the slug type or a plain string. The SDK never checks a slug: an unknown one is
sent as given, and a lookup of one returns `None`.

```python
from statscc import ALL_PLATFORM_FAMILIES, SiegeConfig

config = SiegeConfig.from_entity(client.config.get())
profile = client.profiles.get(profile_id)

record = profile.ranked_season_records.get(config.data.constants.slugs.current_season)
if record:
    print(config.rank(record.rank))

board = client.leaderboards.get_ranked(stat="rp", platform=ALL_PLATFORM_FAMILIES)
```

`SiegeConfig.from_entity` wraps a config you fetched yourself, and `client.config.cached()` returns one from the cache.
Make a slug from a string with its type, as in `RankSlug("v7-gold-ii")`. `ALL_PLATFORM_FAMILIES` is the `all` a
leaderboard's `platform` takes to combine every platform.

## Per-request options

Every method takes `options` to change the client's timeout, retries or headers for one call:

```python
client.profiles.get(
    "f67508fb-fd32-414e-8c8c-e1dff7b2eb92",
    options={"timeout": 5.0, "max_retries": 0, "headers": {"x-app-version": "1.4.0"}},
)
```

To cancel an async call, cancel its task. `asyncio.timeout()` and `task.cancel()` stop the request and any retry left.

## Errors

Every error the SDK raises is a `StatsCCError`. A response outside 2xx raises an `APIError` with `status`, `kind`,
`message`, `request_id`, `headers`, `body`, `rate_limit` and `quota`, as the most specific of these classes:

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

Any other status raises a plain `APIError`. A request that gets no response raises `APIConnectionError`, or its subclass
`APITimeoutError` when it timed out.

```python
import statscc

try:
    client.profiles.get(profile_id)
except statscc.NotFoundError as error:
    print("no such profile", error.kind)
except statscc.QuotaExceededError as error:
    print("quota spent, resets in", error.retry_after, "seconds")
except statscc.APIError as error:
    print(error.status, error.kind, error.message, error.request_id)
```

`403 profile_not_allowed` means the application may read only certain profiles and the request reached another. A
sandbox application can read only its test profiles, at most 5, added in the developer dashboard. Under that limit,
`profiles.search` finds only those profiles and `matches.list_recent` is refused.

Quote `request_id` when you ask for support. It is `req_` and a ULID, such as `req_01jcq7w8zk5m3n4p6r8t0v2x4z`, the same
value as the `x-request-id` header.

## Retries

The client retries a `429 rate_limited`, any 5xx, a timeout and a connection failure, up to `max_retries` times. It
waits the `Retry-After` the API sent, and otherwise backs off 0.5 s, 1 s, 2 s and so on up to 8 s, with up to a quarter
of jitter taken off. A `Retry-After` longer than `max_retry_delay` raises at once. A `429 quota_exceeded` is never
retried: the quota resets `error.retry_after` seconds from now. A 5xx or a 429 is not charged against the quota, so a
retry costs only when it succeeds.

```python
client = StatsCC(max_retries=5, max_retry_delay=120.0)
client.matches.get(match_id, options={"max_retries": 0})
```

## Rate limits and quota

`client.last_response` holds the latest response's `status`, `request_id`, `rate_limit` (`limit`, `remaining`, `reset`
in seconds) and `quota` (`limit`, `remaining`, `reset_at`), each `None` when the response did not send it:

```python
client.profiles.get(profile_id)
meta = client.last_response
if meta and meta.quota and meta.quota.remaining < 100:
    print("quota nearly spent, resets at", meta.quota.reset_at)
```

With calls running at once, `with_response` returns one call's body together with its response:

```python
result = client.profiles.with_response.get(profile_id)
print(result.data.username, result.response.request_id, result.response.rate_limit)
```

## Pagination

A list method returns a page: `page.data` is its body and `page.items` the entries on it. Iterating the page walks every
item, fetching the next page when one runs out:

```python
from itertools import islice

board = client.leaderboards.get_ranked(stat="rp", platform="pc")
print(board.data.pagination.total_items)

# Iterating fetches the next page whenever one runs out, each page a request, so stop after 250 entries
for entry in islice(board, 250):
    print(entry.position, entry.profile.username)

for page in islice(client.items.search(name="black ice").iter_pages(), 2):
    print(len(page.items), page.response.request_id)

next_board = board.get_next_page()  # None on the last page
```

With `AsyncStatsCC`, `await` a list call for its first page, or `async for` over it for every item:

```python
async with AsyncStatsCC() as client:
    first = await client.items.search(name="black ice")
    print(len(first.items), first.data.pagination.total_items)
    # `async for` fetches every page of the results, each one a request
    async for item in client.items.search(name="black ice"):
        print(item.name)
```

## Webhooks

### Verifying requests

`verify` checks a webhook request's [Standard Webhooks](https://www.standardwebhooks.com) signature and returns the
event: a `MatchEndedEvent`, a `ProfileUpdatedEvent`, or an `UnknownWebhookEvent` for a type this version does not know
yet. Pass the raw body before any JSON parsing, the request headers, and the endpoint's signing secret. It needs no API
key and sends no request.

```python
from collections.abc import Mapping

import statscc

client = statscc.StatsCC(None)


def receive(body: bytes, headers: Mapping[str, str]) -> int:
    """Handle one webhook request and return the status to answer with."""
    try:
        event = client.webhooks.verify(body, headers, "whsec_...")
    except statscc.WebhookVerificationError:
        return 400

    if isinstance(event, statscc.MatchEndedEvent):
        for player in event.data.profiles:
            print(player.profile_id, player.result, player.kills, player.deaths)
    elif isinstance(event, statscc.ProfileUpdatedEvent):
        print(event.data.username, event.data.level)  # level is None until the game reports one
    else:
        print("an event this version does not know", event.type)
    return 204
```

A malformed secret, such as the `whsec_...` above left in place, or an empty list of secrets raises a plain
`StatsCCError` rather than `WebhookVerificationError`, so it reaches your framework as a server error instead of a 400
that blames the request. A secret is base64, with or without its `whsec_` prefix.

From a framework, pass the raw body: `receive(await request.body(), request.headers)` in FastAPI or Starlette,
`receive(request.get_data(), request.headers)` in Flask, `receive(request.body, request.headers)` in Django.

`statscc.verify_webhook` is the same function on its own, and takes any headers object with `items()` or a list of
pairs. It refuses a request missing `webhook-id`, `webhook-timestamp` or `webhook-signature`, one whose timestamp is
more than `tolerance` seconds (300 by default) from now, and one no signature matches. `now` sets the time it checks
against, in seconds since the Unix epoch or as an aware `datetime`, for a test, and defaults to the system clock. While
you roll a secret, pass both:

```python
event = statscc.verify_webhook(body, headers, [new_secret, old_secret], tolerance=600)
```

`verify_signature` runs the same checks without parsing the body and returns the body as bytes. Answer with a 2xx fast
and do slow work afterwards: a request that fails or takes longer than 10 s is sent again with the same `event.id`
(`evt_` and a ULID, also in the `webhook-id` header), so use it to skip duplicates.

### Subscribing profiles

An endpoint receives events for the profiles subscribed to it. Subscribe players with a secret key that has the
`webhooks` scope:

```python
for endpoint in client.webhooks.list():
    print(endpoint.id, endpoint.url, endpoint.events, endpoint.subscriptions)

added = client.webhooks.profiles.add(endpoint_id, profile_ids=[profile_id])
print(added.added, added.already_subscribed)

for subscription in client.webhooks.profiles.list(endpoint_id):
    print(subscription.profile_id, subscription.created_at)

client.webhooks.profiles.remove(endpoint_id, profile_ids=[profile_id])
```

`add` and `remove` take 1 to 100 ids a call. `add` raises `ConflictError` with kind `subscription_limit_reached`, and
adds none, when the application's limit would be passed. An endpoint the application does not own raises `NotFoundError`
with kind `unknown_webhook`. An endpoint's id is `wh_` and a ULID, typed `WebhookId`.

## Types

`statscc.types` has a pydantic model for each schema of the OpenAPI document under its OpenAPI name, such as
`FullProfileEntity`, a `TypedDict` for each operation's parameters, and the webhook event types. A field the document
lists values for is a `Literal`, so a `match` over it can be exhaustive, and a value the API adds later is kept as the
string it sent. A field the API adds lands in the model's `model_extra`. The package ships `py.typed` and passes mypy
and pyright in strict mode.

Ids are strings. `RequestId` (`req_`), `WebhookId` (`wh_`) and `WebhookEventId` (`evt_`) name the ones the developer
platform hands out. Profile and match ids are UUIDs.

## Development

Run these from the repo root. [CONTRIBUTING.md](../../CONTRIBUTING.md) explains the setup.

| Job                                    | Command                        |
| -------------------------------------- | ------------------------------ |
| Install the dependencies               | `bun moon run python:setup`    |
| Regenerate the types from `openapi/`   | `bun moon run python:generate` |
| Fix lint, blank lines and formatting   | `bun moon run python:fix`      |
| Run the tests                          | `bun moon run python:test`     |
| Run every check CI runs, on one Python | `bun moon run python:check`    |

`types/siege.py`, `params.py`, `slugs.py` and `config.py` are generated by `scripts/generate.py`: never edit them by
hand. The webhook event bodies in `types/webhooks.py` are written by hand, because the OpenAPI document describes the
API's routes, not the requests stats.cc sends. The tests answer with the document's examples and with responses captured
from the API in `tests/fixtures`, and every Python sample in this README runs in `tests/test_readme.py`. The code
follows [python-style.md](../../.agents/rules/python-style.md).

## License

[MIT](LICENSE)
