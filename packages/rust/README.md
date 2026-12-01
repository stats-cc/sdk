# statscc

The Rust SDK for the [stats.cc](https://stats.cc) Rainbow Six Siege API: one async client on `reqwest`, with a method
per operation, typed errors, automatic retries, pagination as streams and webhook signature verification.

Its types are generated from the API's OpenAPI document, so every parameter and response field matches the API.

## Install

```sh
cargo add statscc
cargo add tokio --features macros,rt-multi-thread
```

The crate needs Rust 1.88 or newer. TLS is rustls with bundled root certificates by default. For the platform's own TLS
library instead, turn the default off and `native-tls` on:

```sh
cargo add statscc --no-default-features --features native-tls
```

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

Parameters and response fields use the API's own `snake_case` names, so the
[API reference](https://developers.stats.cc) reads the same as your code. Game concepts come back as slugs, which
`statscc.config().get()` resolves to display names.

## Configuration

```rust
use std::time::Duration;

# fn main() -> statscc::Result<()> {
let statscc = statscc::StatsCC::builder()
    .api_key("scc_...") // defaults to the STATSCC_API_KEY environment variable
    .base_url("https://api.stats.cc/siege") // defaults to STATSCC_BASE_URL, then this
    .timeout(Duration::from_secs(30)) // per attempt, and a timed-out attempt is retried
    .max_retries(2) // retries of a 429, a 5xx, a timeout or a connection failure
    .max_retry_delay(Duration::from_secs(60)) // the longest Retry-After worth waiting out
    .header("x-my-header", "value") // sent with every request
    .build()?;
# Ok(())
# }
```

`StatsCC::new("scc_...")` takes the API key, a secret key or a publishable one (`scc_pub_...`), and leaves every other
option at its default. `StatsCC::from_env()` reads the key from `STATSCC_API_KEY` instead, and `StatsCC::builder()`
sets any option, the key included, with the key read from `STATSCC_API_KEY` when `.api_key(...)` is not called.

Every route needs an API key. Webhook verification needs none, so call `.no_api_key()` for a client used only to
verify webhooks, and it sends none even when `STATSCC_API_KEY` is set. `.http_client(reqwest::Client)` shares a connection
pool or sets a proxy. A `StatsCC` is cheap to clone, and clones share one connection pool.

## Resources

Every public operation is one method, grouped by resource. Path parameters are positional. A required query is the
next argument, and an optional one goes through `.params(...)`. Query structs are named after the operation, such as
`GetProfileMatchesQuery`, in `statscc::types`.

| Method                                           | Route                                         | Scope                 |
| ------------------------------------------------ | --------------------------------------------- | --------------------- |
| `config().get()`, `.params(ConfigParams)`        | `GET /v2/config`                              |                       |
| `config().objects()`                             | `GET /v2/config/objects`                      |                       |
| `profiles().get(id)`                             | `GET /v2/profiles/{profile_id}`               | `profiles`            |
| `profiles().get_by_username(platform, username)` | `GET /v2/profiles/{platform_slug}/{username}` | `profiles`            |
| `profiles().get_by_vanity(name)`                 | `GET /v2/profiles/vanity/{name}`              | `profiles`            |
| `profiles().search(query)`                       | `GET /v2/profiles/search`                     | `profiles`            |
| `profiles().batch(BatchProfilesBody)`            | `POST /v2/profiles/batch`                     | `profiles`            |
| `profiles().get_summary(id)`                     | `GET /v2/profiles/{profile_id}/summary`       | `profiles`            |
| `profiles().list_matches(id)`                    | `GET /v2/profiles/{profile_id}/matches`       | `profiles`, `matches` |
| `profiles().list_encounters(id)`                 | `GET /v2/profiles/{profile_id}/encounters`    | `profiles`, `matches` |
| `profiles().list_maps(id)`                       | `GET /v2/profiles/{profile_id}/maps`          | `profiles`            |
| `profiles().list_operators(id)`                  | `GET /v2/profiles/{profile_id}/operators`     | `profiles`            |
| `profiles().list_datacenters(id)`                | `GET /v2/profiles/{profile_id}/datacenters`   | `profiles`            |
| `profiles().list_sessions(id)`                   | `GET /v2/profiles/{profile_id}/sessions`      | `profiles`            |
| `profiles().request_update(id)`                  | `POST /v2/profiles/{profile_id}/update`       | `profiles:update`     |
| `matches().get(id)`                              | `GET /v2/matches/{match_id}`                  | `matches`             |
| `matches().batch(BatchMatchesBody)`              | `POST /v2/matches/batch`                      | `matches`             |
| `matches().list_recent()`                        | `GET /v2/matches/recent`                      | `matches`             |
| `leaderboards().get_ranked(query)`               | `GET /v2/leaderboards/ranked`                 | `leaderboards`        |
| `leaderboards().get_standard(query)`             | `GET /v2/leaderboards/standard`               | `leaderboards`        |
| `leaderboards().get_level(query)`                | `GET /v2/leaderboards/level`                  | `leaderboards`        |
| `leaderboards().get_mode(mode, query)`           | `GET /v2/leaderboards/modes/{mode}`           | `leaderboards`        |
| `leaderboards().get_playlist(playlist, query)`   | `GET /v2/leaderboards/playlists/{playlist}`   | `leaderboards`        |
| `distributions().get_ranks()`                    | `GET /v2/distributions/ranks`                 | `leaderboards`        |
| `bans().get_timeline(query)`                     | `GET /v2/bans/timeline`                       | `bans`                |
| `items().search()`                               | `GET /v2/items`                               | `items`               |
| `items().get(id)`                                | `GET /v2/items/{item_id}`                     | `items`               |
| `webhooks().list()`                              | `GET /v2/webhooks`                            | `webhooks`            |
| `webhooks().profiles().list(webhook_id)`         | `GET /v2/webhooks/{webhook_id}/profiles`      | `webhooks`            |
| `webhooks().profiles().add(webhook_id, body)`    | `PUT /v2/webhooks/{webhook_id}/profiles`      | `webhooks`            |
| `webhooks().profiles().remove(webhook_id, body)` | `DELETE /v2/webhooks/{webhook_id}/profiles`   | `webhooks`            |
| `webhooks().verify(payload, headers, secrets)`   | none, verifies a request you received         |                       |

A `Vec` query field, such as `SearchItemsQuery::tags`, is sent once per item, so
`tags: vec!["Y8S3,Y8S4".into(), "rarity_legendary".into()]` asks for legendary items from either season.

A request without a key returns `Error::Authentication`, and a key without the listed scope `Error::MissingScope`.
Config takes a key with any scopes and never counts against the quota, and `config().get()` is not rate limited.
`config().objects()` is, and a key it may not take, such as a revoked application's or one used outside its allowed
addresses, returns `Error::PermissionDenied`. Webhook subscriptions need a secret key and never count against the
quota.

## Per-request options

A method returns a request that does nothing until awaited, so options chain before the `.await`:

```rust,no_run
use std::time::Duration;
use statscc::types::GetProfileQuery;

# async fn run(statscc: statscc::StatsCC, id: &str, app_version: &str) -> statscc::Result<()> {
let profile = statscc
    .profiles()
    .get(id)
    .params(GetProfileQuery { increment_views: Some(false) })
    .timeout(Duration::from_secs(5))
    .max_retries(0)
    .header("x-app-version", app_version)
    .await?;
# Ok(())
# }
```

Dropping the future cancels the request and any retry still to come, so `tokio::time::timeout` or `tokio::select!`
bound a whole call, retries included.

## Errors

Every call returns `statscc::Result<T>`. A response outside 2xx is one of the `Error` variants holding an `ApiError`
with the API's `kind`, `message`, `request_id` and `status`, plus its headers, body, and the rate-limit and quota state
it disclosed.

```rust,no_run
use statscc::Error;

# async fn run(statscc: statscc::StatsCC, id: &str) {
match statscc.profiles().get(id).await {
    Ok(profile) => println!("{}", profile.username),
    // kind is unknown_profile or hidden_profile
    Err(Error::NotFound(error)) => println!("not found: {}", error.kind),
    Err(Error::QuotaExceeded(error)) => println!("quota resets in {:?}", error.retry_after),
    Err(Error::RateLimit(error)) => println!("retry in {:?}", error.retry_after),
    // ask for the scope in the developer dashboard
    Err(Error::MissingScope(error)) => println!("{}", error.message),
    Err(error) => eprintln!("{error} (status {:?}, request id {:?})", error.status(), error.request_id()),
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
| `RateLimit`           | 429 `rate_limited`, with `retry_after`, once retries run out                |
| `QuotaExceeded`       | 429 `quota_exceeded`, with `retry_after` until the window resets            |
| `InternalServer`      | 5xx, such as `503 timeout`, once retries run out                            |
| `Api`                 | any other status                                                            |
| `Connection`          | no response, such as a DNS failure                                          |
| `Timeout`             | an attempt ran past its `timeout`, once retries run out                     |
| `Decode`              | a 2xx body that is not the documented JSON                                  |
| `Config`              | an invalid base URL, header or webhook secret                               |
| `WebhookVerification` | a webhook request failed verification                                       |

A `403 profile_not_allowed` means the application is restricted to certain profiles and the request reached another.
A sandbox application always is: it reads only its test profiles, at most 5, added in the developer dashboard. Under
any such restriction `profiles().search` finds only the listed profiles, and `matches().list_recent` is refused.

`error.kind()`, `error.status()` and `error.request_id()` read the same fields from any variant. Quote the request id
when you contact support. It is `req_` and a ULID, such as `req_01jcq7w8zk5m3n4p6r8t0v2x4z`, the same value the
response's `x-request-id` header carries.

## Retries

A `429 rate_limited`, a 5xx, a timeout or a connection failure is retried up to `max_retries` times (2 by default). The
client waits as long as `Retry-After` asks, or backs off from 0.5 s to 8 s with jitter when it is absent. A
`Retry-After` longer than `max_retry_delay` returns the error at once instead of waiting.

`429 quota_exceeded` is never retried: the quota lasts until its window resets, `error.retry_after` from now.

The API answers `503 timeout` to a request it could not finish in 10 seconds, well inside the client's `timeout`, and
the client retries it like any 5xx. A request answered with a 5xx or a 429 is not charged against the quota, so a
retry costs only when it succeeds.

## Rate limits and quota

Responses to a key carry the application's rate bucket and its quota window closest to running out. Read them from the
latest response, or from one call:

```rust,no_run
use std::time::SystemTime;

# async fn run(statscc: statscc::StatsCC, id: &str) -> statscc::Result<()> {
statscc.profiles().get(id).await?;

if let Some(last) = statscc.last_response() {
    if let Some(quota) = last.quota {
        let wait = quota.reset_at.duration_since(SystemTime::now()).unwrap_or_default();
        println!("{} of {} left, resets in {} s", quota.remaining, quota.limit, wait.as_secs());
    }

    if let Some(rate) = last.rate_limit {
        println!("{} requests left in the bucket, full in {} s", rate.remaining, rate.reset);
    }
}

let response = statscc.profiles().get(id).with_response().await?;
println!("{} {:?}", response.data.username, response.response.quota);
# Ok(())
# }
```

With calls in flight at once, prefer `with_response()`: `last_response()` is whichever response arrived last.

## Pagination

Awaiting a list method gives one page. `.items()` streams every item, fetching the next page as the previous one runs
out, `.pages()` streams whole pages, and `.to_vec(max_items)` collects items up to a cap.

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

while let Some(entry) = entries.try_next().await? {
    println!("{} {}", entry.position, entry.profile.username);
}

let tags = SearchItemsQuery { tags: vec!["rarity_legendary".into()], ..Default::default() };
let items = statscc.items().search().params(tags).to_vec(250).await?;

// Match history pages backwards through `before`, stopping at a short page
let recent = statscc.profiles().list_matches(profile_id).to_vec(100).await?;
# Ok(())
# }
```

Items and leaderboards advance `page` until `pagination.total_pages`. Match history passes the last match's id as
`before` until a page comes back shorter than `limit`, 20 by default. Webhook subscriptions follow `next_cursor` until
it is null, sending no `cursor` for the first page.

Each page is a request, and outside the webhook routes counts against the quota, so cap long walks. The streams are
`Send + 'static`, so they can move into a spawned task.

## Webhooks

### Verifying requests

stats.cc signs webhook requests by the [Standard Webhooks](https://www.standardwebhooks.com) specification. `Webhook`
checks the signature against your endpoint's secret and the timestamp against a tolerance, then returns the typed
event. Pass the raw body: a parsed and re-serialized one will not verify.

```rust,no_run
use axum::body::Bytes;
use axum::http::{HeaderMap, StatusCode};
use statscc::webhooks::{Webhook, WebhookEventData};

async fn handle(headers: HeaderMap, body: Bytes) -> StatusCode {
    let webhook = Webhook::new(&std::env::var("STATSCC_WEBHOOK_SECRET").unwrap_or_default());

    let Ok(event) = webhook.and_then(|webhook| webhook.verify(&body, &headers)) else {
        return StatusCode::BAD_REQUEST;
    };

    match event.data {
        WebhookEventData::MatchEnded(data) => println!("{} {:?}", data.match_id, data.profiles),
        WebhookEventData::ProfileUpdated(data) => println!("{} {:?}", data.username, data.ranks),
        // an event type this version does not know yet, kept as JSON
        WebhookEventData::Unknown { event_type, data } => println!("{event_type}: {data}"),
    }

    StatusCode::NO_CONTENT
}
```

`statscc.webhooks().verify(payload, headers, [secret])` does the same from a client. `verify` takes headers as an
`http::HeaderMap` (axum, actix-web, hyper, reqwest), a `HashMap`, a `BTreeMap` or a
slice of pairs, read case-insensitively. Requests older or newer than 5 minutes are refused, and `.tolerance(Duration)`
changes that. Answer with a 2xx quickly and do slow work afterwards: a request that fails or takes longer than 10 s is
retried, with the same `event.id`, so use it to skip duplicates. It is `evt_` and a ULID, such as
`evt_01jcq7w8zk5m3n4p6r8t0v2x4z`, and the `webhook-id` header carries the same value.

**Rolling a secret.** A roll keeps the old secret signing for the grace you choose, none, 1 hour or 24 hours, and until
then each request carries one signature per valid secret, so a receiver holding either secret keeps verifying. To
switch over without a gap, pass both:

```rust,no_run
# use statscc::webhooks::Webhook;
# fn run(new_secret: &str, old_secret: &str) -> statscc::Result<()> {
let webhook = Webhook::with_secrets([new_secret, old_secret])?;
# Ok(())
# }
```

To try a handler locally, the [`stats` CLI](../../cli) runs `stats webhooks listen`, which verifies and prints the
events posted to it.

### Subscribing profiles

An endpoint receives events for the profiles subscribed to it. Subscribe players as your bot meets them, with a secret
key holding the `webhooks` scope:

```rust,no_run
use futures::TryStreamExt;
use statscc::types::WebhookProfilesBody;

# async fn run(statscc: statscc::StatsCC, profile_id: &str) -> statscc::Result<()> {
let endpoints = statscc.webhooks().list().await?;
let endpoint = &endpoints[0];

let body = WebhookProfilesBody { profile_ids: vec![profile_id.to_owned()] };
let added = statscc.webhooks().profiles().add(&endpoint.id, body.clone()).await?;
println!("{} added, {} already subscribed", added.added, added.already_subscribed);

let mut subscriptions = statscc.webhooks().profiles().list(&endpoint.id).items();

while let Some(subscription) = subscriptions.try_next().await? {
    println!("{} since {}", subscription.profile_id, subscription.created_at);
}

statscc.webhooks().profiles().remove(&endpoint.id, body).await?;
# Ok(())
# }
```

`add` and `remove` take 1 to 100 ids a call. Passing the application's subscription cap returns `Error::Conflict`
with kind `subscription_limit_reached` and adds none. An endpoint the application does not own returns
`Error::NotFound` with kind `unknown_webhook`.

An endpoint's id is a `WebhookId`, `wh_` and a ULID such as `wh_01jcq7w8zk5m3n4p6r8t0v2x4z`. Build one you stored
with `WebhookId::from(id)`. The SDK sends it as given, and anything else returns `Error::Validation` whose issue has
kind `ValidationKind::InvalidId`.

## Types

Every schema of the API is a type in `statscc::types` under its OpenAPI name, such as `FullProfileEntity` and
`MatchDetailsEntity`, generated by `cargo generate` from [`openapi/siege.json`](../../openapi/siege.json). Ids and
timestamps are the `String`s the API sends, never parsed.

The ids the developer platform hands out are a prefix and a 26-character ULID. `WebhookId` (`wh_`) and `RequestId`
(`req_`), which the document names, are newtypes over `String`, so a profile id cannot be passed where an endpoint's
belongs. Each derefs to its `String` and prints as it. `webhooks::WebhookEventId` (`evt_`) is a `String` alias. Profile
and match ids are UUIDs, as `String`s.

Every enum is open, so a value the API adds later still decodes. A string enum, such as `SearchResultType`, has an
`Unknown(String)` variant holding the value sent, and a tagged union, such as `ExternalBanEntity`, an `Unknown`
variant. None is `#[non_exhaustive]`, so a `match` that names every known variant and `Unknown` stays exhaustive,
and the compiler points at it when a release adds a variant.

The document describes the API's routes, not the requests stats.cc sends, so the webhook event bodies in
`statscc::webhooks` are written by hand, to the shape the stats.cc webhooks service sends.

## Development

```sh
cargo generate --check   # the generated types match openapi/siege.json
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked   # unit, integration and doc tests, this README's samples included
cargo +1.88 check --package statscc --locked   # the minimum supported Rust version
```

After refreshing `openapi/siege.json`, run `cargo generate` and commit the document and `src/generated.rs` together.
Tests answer from a local server with the document's examples, and with responses captured from the API under
`tests/fixtures` for what the examples miss. `src/generated.rs` is never edited by hand: change `codegen` instead.

## License

MIT
