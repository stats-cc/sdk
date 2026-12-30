# statscc

The Rust SDK for the [stats.cc](https://stats.cc) Rainbow Six Siege API. One async client with a method per API call,
typed errors, retries, pagination, a config cache with typed slugs, and webhook verification. The types are generated
from the API's OpenAPI document, so they match the API field for field.

## Install

```sh
cargo add statscc
cargo add tokio --features macros,rt-multi-thread
```

Needs Rust 1.88 or newer. TLS uses rustls by default. For the platform's own TLS library, use
`cargo add statscc --no-default-features --features native-tls`.

Some samples below need crates of their own: `futures` (`cargo add futures`) for `TryStreamExt` in the pagination and
subscription samples, `axum` (`cargo add axum`) for the webhook handler, and `reqwest` 0.12 (`cargo add reqwest@0.12`)
to build the client you pass to `.http_client(...)`.

## Quickstart

```rust,no_run
use statscc::StatsCC;
use statscc::types::GetProfileMatchesQuery;

#[tokio::main]
async fn main() -> statscc::Result<()> {
    let statscc = StatsCC::new("scc_...")?;

    let profile = statscc.profiles().get_by_username("pc", "Nordwind").await?;
    println!("{} is level {}", profile.username, profile.level);

    let query = GetProfileMatchesQuery { playlist: Some("ranked".into()), limit: Some(5), ..Default::default() };

    for found in statscc.profiles().list_matches(&profile.id).params(query).await? {
        println!("{} {} kills", found.map, found.player_summary.kills);
    }

    Ok(())
}
```

`Nordwind` is a placeholder: replace it with a real player's username, or the lookup returns `Error::NotFound` with kind
`unknown_profile`.

Fields and parameters keep the API's `snake_case` names, so the [API reference](https://developers.stats.cc) reads the
same as your code.

## Configuration

```rust
use std::time::Duration;

# fn main() -> statscc::Result<()> {
let statscc = statscc::StatsCC::builder()
    .api_key("scc_...") // default: STATSCC_API_KEY
    .base_url("https://api.stats.cc/siege") // default: STATSCC_BASE_URL, then this
    .timeout(Duration::from_secs(30)) // per attempt
    .max_retries(2)
    .max_retry_delay(Duration::from_secs(60)) // the longest Retry-After worth waiting for
    .header("x-my-header", "value") // sent with every request
    .build()?;
# Ok(())
# }
```

- `StatsCC::new(key)` takes a secret or publishable key and leaves the rest at the defaults
- `StatsCC::from_env()` reads the key from `STATSCC_API_KEY`
- `.no_api_key()` sends no key, for a client that only verifies webhooks
- `.http_client(reqwest::Client)` shares a connection pool or sets a proxy
- `.config_cache(...)` turns on the config cache, as [below](#config-and-slugs)

A `StatsCC` is cheap to clone, and clones share one connection pool.

## Resources

One method per API call, grouped by resource. Path parameters come first. A required query is the next argument, and an
optional one goes through `.params(...)`. Query structs are named after the call, such as `GetProfileMatchesQuery`, in
`statscc::types`.

| Method                                           | Route                                             | Scope                 |
| ------------------------------------------------ | ------------------------------------------------- | --------------------- |
| `config().get()`, `.params(ConfigParams)`        | `GET /v2/config`                                  |                       |
| `config().objects()`                             | `GET /v2/config/objects`                          |                       |
| `profiles().get(id)`                             | `GET /v2/profiles/{profile_id}`                   | `profiles`            |
| `profiles().get_by_username(platform, username)` | `GET /v2/profiles/{platform_slug}/{username}`     | `profiles`            |
| `profiles().get_by_vanity(name)`                 | `GET /v2/profiles/vanity/{name}`                  | `profiles`            |
| `profiles().search(query)`                       | `GET /v2/profiles/search`                         | `profiles`            |
| `profiles().batch(BatchProfilesBody)`            | `POST /v2/profiles/batch`                         | `profiles`            |
| `profiles().get_summary(id)`                     | `GET /v2/profiles/{profile_id}/summary`           | `profiles`            |
| `profiles().list_matches(id)`                    | `GET /v2/profiles/{profile_id}/matches`           | `profiles`, `matches` |
| `profiles().list_encounters(id)`                 | `GET /v2/profiles/{profile_id}/encounters`        | `profiles`, `matches` |
| `profiles().list_maps(id)`                       | `GET /v2/profiles/{profile_id}/maps`              | `profiles`            |
| `profiles().list_operators(id)`                  | `GET /v2/profiles/{profile_id}/operators`         | `profiles`            |
| `profiles().list_datacenters(id)`                | `GET /v2/profiles/{profile_id}/datacenters`       | `profiles`            |
| `profiles().list_sessions(id)`                   | `GET /v2/profiles/{profile_id}/sessions`          | `profiles`            |
| `profiles().get_wrapped(id)`                     | `GET /v2/profiles/{profile_id}/wrapped`           | `profiles`            |
| `profiles().list_wrapped_platforms(id)`          | `GET /v2/profiles/{profile_id}/wrapped/platforms` | `profiles`            |
| `profiles().request_update(id)`                  | `POST /v2/profiles/{profile_id}/update`           | `profiles:update`     |
| `matches().get(id)`                              | `GET /v2/matches/{match_id}`                      | `matches`             |
| `matches().batch(BatchMatchesBody)`              | `POST /v2/matches/batch`                          | `matches`             |
| `matches().list_recent()`                        | `GET /v2/matches/recent`                          | `matches`             |
| `leaderboards().get_ranked(query)`               | `GET /v2/leaderboards/ranked`                     | `leaderboards`        |
| `leaderboards().get_level(query)`                | `GET /v2/leaderboards/level`                      | `leaderboards`        |
| `leaderboards().get_mode(mode, query)`           | `GET /v2/leaderboards/modes/{mode}`               | `leaderboards`        |
| `leaderboards().get_playlist(playlist, query)`   | `GET /v2/leaderboards/playlists/{playlist}`       | `leaderboards`        |
| `distributions().get_ranks()`                    | `GET /v2/distributions/ranks`                     | `leaderboards`        |
| `distributions().get_wrapped()`                  | `GET /v2/distributions/wrapped`                   | `leaderboards`        |
| `bans().get_timeline(query)`                     | `GET /v2/bans/timeline`                           | `bans`                |
| `items().search()`                               | `GET /v2/items`                                   | `items`               |
| `items().get(id)`                                | `GET /v2/items/{item_id}`                         | `items`               |
| `stats().get()`                                  | `GET /v2/stats`                                   | `matches`             |
| `webhooks().list()`                              | `GET /v2/webhooks`                                | `webhooks`            |
| `webhooks().profiles().list(webhook_id)`         | `GET /v2/webhooks/{webhook_id}/profiles`          | `webhooks`            |
| `webhooks().profiles().add(webhook_id, body)`    | `PUT /v2/webhooks/{webhook_id}/profiles`          | `webhooks`            |
| `webhooks().profiles().remove(webhook_id, body)` | `DELETE /v2/webhooks/{webhook_id}/profiles`       | `webhooks`            |
| `webhooks().verify(payload, headers, secrets)`   | none: checks a request you received               |                       |

- Send a key on every request. For now the API still answers a request without one, limited per address and with none of
  an application's limits, but it will answer 401 (`Error::Authentication`) once keys are required
- An unknown, revoked or expired key gets `Error::Authentication`, and a key without the listed scope
  `Error::MissingScope`
- Config takes a key with any scope and never counts against the quota
- A `Vec` query field is sent once per item, so `tags: vec!["Y8S3,Y8S4".into(), "rarity_legendary".into()]` asks for
  legendary items from either season

## Config and slugs

Responses name game concepts by slug, such as a rank or a map. Each kind of slug has its own type in `statscc::types`:
`RankSlug`, `MapSlug`, `SeasonSlug` and 20 more, one per collection of `GET /v2/config`. Turn the config cache on, then
look slugs up in it:

```rust,no_run
use statscc::types::RankSlug;
use statscc::{ConfigCacheOptions, StatsCC};

# async fn run(id: &str) -> statscc::Result<()> {
let statscc = StatsCC::builder().api_key("scc_...").config_cache(ConfigCacheOptions::default()).build()?;

let config = statscc.config().cached().await?;
let profile = statscc.profiles().get(id).await?;
let season = &config.data().constants.slugs.current_season;

if let Some(record) = profile.ranked_season_records.get(season)
    && let Some(rank) = config.rank(&record.rank)
{
    println!("{} is {}", profile.username, rank.display);
}

let gold = config.rank(&RankSlug::from("v7-gold-ii"));
# Ok(())
# }
```

- A lookup takes only its own slug type, so `config.map(&profile.platform)` does not compile
- A parameter takes a slug type or a plain string: `get_by_username("pc", ...)`, or `platform: "pc".into()` in a query
- `cached()` fetches once, then answers from the copy until it is older than the refresh interval, an hour by default
- `refresh()` fetches now. `start_background_refresh()` keeps the copy current from a Tokio task until its handle is
  stopped or dropped
- When refreshing a stale copy fails, `cached()` returns the old copy, passes the error to `on_refresh_error`, and
  serves the old copy for a minute before it fetches again
- `config().get()` always fetches and never touches the cache. `SiegeConfig::from(entity)` wraps a config you fetched
- `PlatformFamilySlug::all()` is the `platform` a leaderboard takes for every platform at once

```rust,no_run
use std::time::Duration;
use statscc::ConfigCacheOptions;

# async fn run() -> statscc::Result<()> {
let options = ConfigCacheOptions::default()
    .refresh_interval(Duration::from_secs(15 * 60))
    .locale("fr")
    .on_refresh_error(|error| eprintln!("config refresh failed: {error}"));

let statscc = statscc::StatsCC::builder().config_cache(options).build()?;
let refresh = statscc.config().start_background_refresh()?;
# Ok(())
# }
```

## Per-request options

A method returns a request that does nothing until awaited, so options go before the `.await`:

```rust,no_run
use std::time::Duration;
use statscc::types::GetProfileQuery;

# async fn run(statscc: statscc::StatsCC, id: &str) -> statscc::Result<()> {
let profile = statscc
    .profiles()
    .get(id)
    .params(GetProfileQuery { increment_views: Some(false) })
    .timeout(Duration::from_secs(5))
    .max_retries(0)
    .header("x-app-version", "1.4.0")
    .await?;
# Ok(())
# }
```

Dropping the future cancels the request and any retry still to come, so `tokio::time::timeout` bounds a whole call.

## Errors

Every call returns `statscc::Result<T>`. A response outside 2xx is an `Error` variant holding an `ApiError` with the
API's `kind`, `message`, `request_id` and `status`, plus the headers, body, and rate-limit and quota state.

```rust,no_run
use statscc::Error;

# async fn run(statscc: statscc::StatsCC, id: &str) {
match statscc.profiles().get(id).await {
    Ok(profile) => println!("{}", profile.username),
    Err(Error::NotFound(error)) => println!("not found: {}", error.kind),
    Err(Error::QuotaExceeded(error)) => println!("quota resets in {:?}", error.retry_after),
    Err(Error::RateLimit(error)) => println!("retry in {:?}", error.retry_after),
    Err(error) => eprintln!("{error} (request id {:?})", error.request_id()),
}
# }
```

| Variant               | When                                                                        |
| --------------------- | --------------------------------------------------------------------------- |
| `BadRequest`          | 400                                                                         |
| `Validation`          | 400 `validation_failure`, with `issues` naming each rejected parameter      |
| `Authentication`      | 401                                                                         |
| `PermissionDenied`    | 403, such as `application_revoked`, `ip_not_allowed`, `profile_not_allowed` |
| `MissingScope`        | 403 `missing_scope`                                                         |
| `NotFound`            | 404, such as `unknown_profile` or `unknown_webhook`                         |
| `Conflict`            | 409, such as `profile_update_too_soon` or `subscription_limit_reached`      |
| `RateLimit`           | 429 `rate_limited`, once retries run out                                    |
| `QuotaExceeded`       | 429 `quota_exceeded`, with `retry_after` until the quota resets             |
| `InternalServer`      | 5xx, once retries run out                                                   |
| `Api`                 | any other status                                                            |
| `Connection`          | no response, such as a DNS failure                                          |
| `Timeout`             | an attempt ran past its `timeout`, once retries run out                     |
| `Decode`              | a 2xx body that is not the documented JSON                                  |
| `Config`              | an invalid setting, such as a base URL, or the config cache is off          |
| `WebhookVerification` | a webhook request failed verification                                       |

`403 profile_not_allowed` means the application is limited to certain profiles and the request reached another. A
sandbox application always is: it reads only its test profiles, at most 5, added in the developer dashboard. Under such
a limit, `profiles().search` finds only those profiles, and `matches().list_recent` is refused.

`error.kind()`, `error.status()` and `error.request_id()` work on any variant. Quote the request id, `req_` and a ULID,
when you contact support.

## Retries

A `429 rate_limited`, a 5xx, a timeout or a connection failure is retried up to `max_retries` times, 2 by default. The
client waits as long as `Retry-After` asks, or backs off from 0.5 s to 8 s with jitter. A `Retry-After` longer than
`max_retry_delay` returns the error at once.

`429 quota_exceeded` is never retried, since the quota lasts until it resets. A 5xx or 429 is not charged against the
quota, so a retry costs only when it succeeds. The API answers `503 timeout` to a request it could not finish in 10 s,
and the client retries it like any 5xx.

## Rate limits and quota

Each response to a key carries the rate bucket and the quota window closest to running out:

```rust,no_run
# async fn run(statscc: statscc::StatsCC, id: &str) -> statscc::Result<()> {
let response = statscc.profiles().get(id).with_response().await?;

if let Some(quota) = response.response.quota {
    println!("{} of {} requests left", quota.remaining, quota.limit);
}

if let Some(rate) = statscc.last_response().and_then(|last| last.rate_limit) {
    println!("{} left in the bucket, full in {} s", rate.remaining, rate.reset);
}
# Ok(())
# }
```

`last_response()` is whichever response arrived last, so with calls running at once, use `with_response()`.

## Pagination

Awaiting a list method gives one page. `.items()` streams every item and fetches pages as needed, `.pages()` streams
whole pages, and `.to_vec(max)` collects up to `max` items.

```rust,no_run
use futures::TryStreamExt;
use statscc::types::{GetRankedLeaderboardQuery, SearchItemsQuery};

# async fn run(statscc: statscc::StatsCC, profile_id: &str) -> statscc::Result<()> {
let query = GetRankedLeaderboardQuery {
    stat: "rp".into(),
    platform: "pc".into(),
    page: None,
    per_page: None,
    season: None,
};

let mut entries = statscc.leaderboards().get_ranked(query).items();

// The stream fetches the next page whenever one runs out, and each page is a request, so stop early
while let Some(entry) = entries.try_next().await? {
    println!("{} {}", entry.position, entry.profile.username);

    if entry.position >= 250 {
        break;
    }
}

let legendary = SearchItemsQuery { tags: vec!["rarity_legendary".into()], ..Default::default() };
let items = statscc.items().search().params(legendary).to_vec(250).await?;
let recent = statscc.profiles().list_matches(profile_id).to_vec(100).await?;
# Ok(())
# }
```

Items and leaderboards count pages up to `total_pages`. Match history pages back with `before` until a page is shorter
than `limit`. Webhook subscriptions follow `next_cursor`. Each page is a request, and outside webhooks counts against
the quota, so cap long walks.

## Webhooks

### Verifying requests

stats.cc signs webhook requests by the [Standard Webhooks](https://www.standardwebhooks.com) specification. `Webhook`
checks the signature and timestamp, then returns the typed event. Pass the raw body, not a re-serialized one.

```rust,no_run
use axum::body::Bytes;
use axum::http::{HeaderMap, StatusCode};
use statscc::webhooks::{Webhook, WebhookEventData};

async fn handle(headers: HeaderMap, body: Bytes) -> StatusCode {
    let secret = std::env::var("STATSCC_WEBHOOK_SECRET").unwrap_or_default();

    // A malformed secret is this server's fault, not the request's
    let Ok(webhook) = Webhook::new(&secret) else {
        return StatusCode::INTERNAL_SERVER_ERROR;
    };

    let Ok(event) = webhook.verify(&body, &headers) else {
        return StatusCode::BAD_REQUEST;
    };

    match event.data {
        WebhookEventData::MatchEnded(data) => println!("{} on {}", data.match_id, data.map),
        WebhookEventData::ProfileUpdated(data) => println!("{} {:?}", data.username, data.ranks),
        WebhookEventData::Unknown { event_type, .. } => println!("{event_type} is new to this version"),
    }

    StatusCode::NO_CONTENT
}
```

- `verify` reads headers from an `http::HeaderMap`, a `HashMap`, a `BTreeMap` or a slice of pairs
- A request more than 5 minutes old or early is refused. `.tolerance(Duration)` changes that, and
  `verify_at(payload, headers, now)` checks against `now`, a `SystemTime`, in place of the system clock, for a test
- `Webhook::new` returns `Error::Config` for a malformed secret, and `with_secrets` for an empty list too. A secret is
  base64, with or without its `whsec_` prefix
- Answer 2xx quickly. A request that fails or takes over 10 s is sent again with the same `event.id`, so skip duplicates
  by it
- `Webhook::with_secrets([new, old])` verifies against both while you roll a secret
- `statscc.webhooks().verify(payload, headers, [secret])` does the same from a client

To try a handler locally, [`stats webhooks listen`](../../cli#receive-webhooks-locally) verifies and prints the events
sent to it.

### Subscribing profiles

An endpoint gets events for the profiles subscribed to it. With a secret key that has the `webhooks` scope:

```rust,no_run
use futures::TryStreamExt;
use statscc::types::{WebhookId, WebhookProfilesBody};

# async fn run(statscc: statscc::StatsCC, profile_id: &str) -> statscc::Result<()> {
let endpoint = WebhookId::from("wh_01jcq7w8zk5m3n4p6r8t0v2x4z");
let body = WebhookProfilesBody { profile_ids: vec![profile_id.to_owned()] };

let added = statscc.webhooks().profiles().add(&endpoint, body.clone()).await?;
println!("{} added, {} already subscribed", added.added, added.already_subscribed);

let subscriptions: Vec<_> = statscc.webhooks().profiles().list(&endpoint).items().try_collect().await?;
statscc.webhooks().profiles().remove(&endpoint, body).await?;
# Ok(())
# }
```

`add` and `remove` take 1 to 100 ids. Going past the application's cap returns `Error::Conflict`
(`subscription_limit_reached`) and adds none. `webhooks().list()` gives each endpoint's `WebhookId`.

## Types

- Every API schema is a type in `statscc::types` under its OpenAPI name, such as `FullProfileEntity`
- Ids and timestamps are the `String`s the API sends. `WebhookId` and `RequestId` are their own types, and profile and
  match ids are plain `String`s
- Every slug has a type per config collection, as [above](#config-and-slugs)
- Every enum has an `Unknown` variant, so a value the API adds later still decodes, and a `match` on the known values
  stays exhaustive
- The webhook event types in `statscc::webhooks` are written by hand, since the OpenAPI document describes only the
  API's routes

## Development

From the repo root:

| Job                              | Command                      |
| -------------------------------- | ---------------------------- |
| Regenerate the types and lookups | `bun moon run rust:generate` |
| Run the tests                    | `bun moon run rust:test`     |
| Format                           | `bun moon run rust:fix`      |
| Every check CI runs              | `bun moon run rust:check`    |
| Build on the oldest Rust, 1.88   | `bun moon run rust:msrv`     |

`rust:generate` writes `src/generated.rs` and `src/config/lookups.rs` from `openapi/siege.json` and
`openapi/slugs.json`, through the generator in `codegen`. Never edit them by hand. The tests run against a local server
answering with the document's examples, and with real responses captured under `tests/fixtures`. `rust:test` also
compiles every sample in this README.

## License

MIT
