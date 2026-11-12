# statscc

The Rust SDK for the [stats.cc](https://stats.cc) Rainbow Six Siege API: one async client on `reqwest` and `rustls`,
with a method per operation, typed errors, automatic retries, pagination as streams and webhook signature verification.

Its types are generated from the API's OpenAPI document, so every parameter and response field matches the API.

## Install

```sh
cargo add statscc
cargo add tokio --features macros,rt-multi-thread
```

## Quickstart

```rust
use statscc::StatsCC;
use statscc::types::GetProfileMatchesQuery;

#[tokio::main]
async fn main() -> statscc::Result<()> {
	// Reads STATSCC_API_KEY from the environment
	let statscc = StatsCC::new()?;

	let profile = statscc.profiles().get_by_username("ubi", "Beaulo").await?;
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

let statscc = statscc::StatsCC::builder()
	.api_key("scc_...") // defaults to the STATSCC_API_KEY environment variable
	.base_url("https://api.stats.cc/siege") // defaults to STATSCC_BASE_URL, then this
	.timeout(Duration::from_secs(30)) // per attempt; a timed-out attempt is retried
	.max_retries(2) // retries of a 429, a 5xx, a timeout or a connection failure
	.max_retry_delay(Duration::from_secs(60)) // the longest Retry-After worth waiting out
	.header("x-my-header", "value") // sent with every request
	.build()?;
```

Config, leaderboards, distributions, bans, items and webhook verification work without an API key. Call
`.no_api_key()` to send none even when `STATSCC_API_KEY` is set. `.http_client(reqwest::Client)` shares a connection
pool or sets a proxy. A `StatsCC` is cheap to clone, and clones share one connection pool.

## Resources

Every public operation is one method, grouped by resource. Path parameters are positional. A required query is the
next argument, and an optional one goes through `.params(...)`. Query structs are named after the operation, such as
`GetProfileMatchesQuery`, in `statscc::types`.

| Method                                              | Route                                         | Scope                 |
| --------------------------------------------------- | --------------------------------------------- | --------------------- |
| `config().get()`, `.params(ConfigParams)`           | `GET /v2/config`                              |                       |
| `config().objects()`                                | `GET /v2/config/objects`                      |                       |
| `profiles().get(id)`                                | `GET /v2/profiles/{profile_id}`               | `profiles`            |
| `profiles().get_by_username(platform, username)`    | `GET /v2/profiles/{platform_slug}/{username}` | `profiles`            |
| `profiles().get_by_vanity(name)`                    | `GET /v2/profiles/vanity/{name}`              | `profiles`            |
| `profiles().search(query)`                          | `GET /v2/profiles/search`                     | `profiles`            |
| `profiles().batch(BatchProfilesBody)`               | `POST /v2/profiles/batch`                     | `profiles`            |
| `profiles().get_summary(id)`                        | `GET /v2/profiles/{profile_id}/summary`       | `profiles`            |
| `profiles().list_matches(id)`                       | `GET /v2/profiles/{profile_id}/matches`       | `profiles`, `matches` |
| `profiles().list_encounters(id)`                    | `GET /v2/profiles/{profile_id}/encounters`    | `profiles`, `matches` |
| `profiles().list_maps(id)`                          | `GET /v2/profiles/{profile_id}/maps`          | `profiles`            |
| `profiles().list_operators(id)`                     | `GET /v2/profiles/{profile_id}/operators`     | `profiles`            |
| `profiles().list_datacenters(id)`                   | `GET /v2/profiles/{profile_id}/datacenters`   | `profiles`            |
| `profiles().list_sessions(id)`                      | `GET /v2/profiles/{profile_id}/sessions`      | `profiles`            |
| `profiles().request_update(id)`                     | `POST /v2/profiles/{profile_id}/update`       | `profiles:update`     |
| `matches().get(id)`                                 | `GET /v2/matches/{match_id}`                  | `matches`             |
| `matches().batch(BatchMatchesBody)`                 | `POST /v2/matches/batch`                      | `matches`             |
| `matches().list_recent()`                           | `GET /v2/matches/recent`                      | `matches`             |
| `leaderboards().get_ranked(query)`                  | `GET /v2/leaderboards/ranked`                 | `leaderboards`        |
| `leaderboards().get_standard(query)`                | `GET /v2/leaderboards/standard`               | `leaderboards`        |
| `leaderboards().get_level(query)`                   | `GET /v2/leaderboards/level`                  | `leaderboards`        |
| `leaderboards().get_mode(mode, query)`              | `GET /v2/leaderboards/modes/{mode}`           | `leaderboards`        |
| `leaderboards().get_playlist(playlist, query)`      | `GET /v2/leaderboards/playlists/{playlist}`   | `leaderboards`        |
| `distributions().get_ranks()`                       | `GET /v2/distributions/ranks`                 | `leaderboards`        |
| `bans().get_timeline(query)`                        | `GET /v2/bans/timeline`                       | `bans`                |
| `items().search()`                                  | `GET /v2/items`                               | `items`               |
| `items().get(id)`                                   | `GET /v2/items/{item_id}`                     | `items`               |
| `webhooks().list()`                                 | `GET /v2/webhooks`                            | `webhooks`            |
| `webhooks().profiles().list(webhook_id)`            | `GET /v2/webhooks/{webhook_id}/profiles`      | `webhooks`            |
| `webhooks().profiles().add(webhook_id, body)`       | `PUT /v2/webhooks/{webhook_id}/profiles`      | `webhooks`            |
| `webhooks().profiles().remove(webhook_id, body)`    | `DELETE /v2/webhooks/{webhook_id}/profiles`   | `webhooks`            |
| `webhooks().verify(payload, headers, secret)`       | none, verifies a request you received         |                       |

Config needs no key and never counts. Leaderboards, distributions, bans and items are open without a key, and a request
that sends one needs the listed scope and counts against the quota. Webhook subscriptions need a secret key.

## Per-request options

A method returns a request that does nothing until awaited, so options chain before the `.await`:

```rust
use std::time::Duration;
use statscc::types::GetProfileQuery;

let profile = statscc
	.profiles()
	.get(id)
	.params(GetProfileQuery { increment_views: Some(false) })
	.timeout(Duration::from_secs(5))
	.max_retries(0)
	.header("x-trace-id", trace_id)
	.await?;
```

Dropping the future cancels the request and any retry still to come, so `tokio::time::timeout` or `tokio::select!`
bound a whole call, retries included.

## Errors

Every call returns `statscc::Result<T>`. A response outside 2xx is one of the `Error` variants holding an `ApiError`
with the API's `kind`, `message`, `request_id` and `status`, plus its headers, body, and the rate-limit and quota state
it disclosed.

```rust
use statscc::Error;

match statscc.profiles().get(id).await {
	Ok(profile) => println!("{}", profile.username),
	// kind is unknown_profile or hidden_profile
	Err(Error::NotFound(error)) => println!("not found: {}", error.kind),
	Err(Error::QuotaExceeded(error)) => println!("quota resets at {:?}", error.quota.map(|q| q.reset_at)),
	Err(Error::RateLimited(error)) => println!("retry in {:?}", error.retry_after),
	// ask for the scope in the developer dashboard
	Err(Error::MissingScope(error)) => println!("{}", error.message),
	Err(error) => eprintln!("{error} (status {:?}, request id {:?})", error.status(), error.request_id()),
}
```

| Variant               | When                                                                        |
| --------------------- | --------------------------------------------------------------------------- |
| `BadRequest`          | 400                                                                         |
| `Validation`          | 400 `validation_failure`, with `issues` naming each rejected parameter      |
| `Authentication`      | 401                                                                         |
| `PermissionDenied`    | 403, such as `application_revoked`, `ip_not_allowed`, `profile_not_allowed` |
| `MissingScope`        | 403 `missing_scope`                                                         |
| `NotFound`            | 404                                                                         |
| `Conflict`            | 409, such as `profile_update_too_soon` or `subscription_limit_reached`      |
| `RateLimited`         | 429 `rate_limited`, once retries run out                                    |
| `QuotaExceeded`       | 429 `quota_exceeded`                                                        |
| `InternalServer`      | 5xx, once retries run out                                                   |
| `Api`                 | any other status                                                            |
| `Connection`          | no response, such as a DNS failure                                          |
| `Timeout`             | an attempt ran past its `timeout`, once retries run out                     |
| `Decode`              | a 2xx body that is not the documented JSON                                  |
| `Config`              | an invalid base URL, header or webhook secret                               |
| `WebhookVerification` | a webhook request failed verification                                       |

`error.kind()`, `error.status()` and `error.request_id()` read the same fields from any variant. Quote the request id
when you contact support.

## Retries

A `429 rate_limited`, a 5xx, a timeout or a connection failure is retried up to `max_retries` times (2 by default). The
client waits as long as `Retry-After` asks, or backs off from 0.5 s to 8 s with jitter when it is absent. A
`Retry-After` longer than `max_retry_delay` returns the error at once instead of waiting.

`429 quota_exceeded` is never retried: the quota lasts until its window resets, which `error.quota` gives.

## Rate limits and quota

Responses to a key carry the application's rate bucket and its quota window closest to running out. Read them from the
latest response, or from one call:

```rust
statscc.profiles().get(id).await?;
if let Some(last) = statscc.last_response() {
	if let Some(quota) = last.quota {
		println!("{} of {} left until {:?}", quota.remaining, quota.limit, quota.reset_at);
	}
	if let Some(rate) = last.rate_limit {
		println!("{} requests left in the bucket, full in {} s", rate.remaining, rate.reset);
	}
}

let response = statscc.profiles().get(id).with_response().await?;
println!("{} {:?}", response.data.username, response.response.quota);
```

With calls in flight at once, prefer `with_response()`: `last_response()` is whichever response arrived last.

## Pagination

Awaiting a list method gives one page. `.items()` streams every item, fetching the next page as the previous one runs
out, `.pages()` streams whole pages, and `.to_vec(max_items)` collects items up to a cap.

```rust
use futures::TryStreamExt;
use statscc::types::{GetRankedLeaderboardQuery, SearchItemsQuery};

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

let tags = SearchItemsQuery { tags: vec!["black-ice".into()], ..Default::default() };
let items = statscc.items().search().params(tags).to_vec(250).await?;

// Match history pages backwards through `before`, stopping at a short page
let recent = statscc.profiles().list_matches(profile_id).to_vec(100).await?;
```

Each page is a request and counts against the quota, so cap long walks. The streams are `Send + 'static`, so they can
move into a spawned task.

## Webhooks

### Verifying requests

stats.cc signs webhook requests by the [Standard Webhooks](https://www.standardwebhooks.com) specification. `Webhook`
checks the signature against your endpoint's secret and the timestamp against a tolerance, then returns the typed
event. Pass the raw body: a parsed and re-serialized one will not verify.

```rust
use axum::body::Bytes;
use axum::http::{HeaderMap, StatusCode};
use statscc::webhooks::{Webhook, WebhookEventData};

async fn handle(headers: HeaderMap, body: Bytes) -> StatusCode {
	let webhook = Webhook::new(&std::env::var("STATSCC_WEBHOOK_SECRET").unwrap_or_default());
	let Ok(event) = webhook.and_then(|webhook| webhook.verify(&body, &headers)) else {
		return StatusCode::BAD_REQUEST;
	};
	match event.data {
		WebhookEventData::MatchCompleted(data) => println!("{} {:?}", data.match_id, data.profiles),
		WebhookEventData::ProfileUpdated(data) => println!("{} {:?}", data.username, data.ranks),
		_ => {}
	}
	StatusCode::NO_CONTENT
}
```

`verify` takes headers as an `http::HeaderMap` (axum, actix-web, hyper, reqwest), a `HashMap`, a `BTreeMap` or a
slice of pairs, read case-insensitively. Requests older or newer than 5 minutes are refused; `.tolerance(Duration)`
changes that. Answer with a 2xx quickly and do slow work afterwards: a request that fails or takes longer than 10 s is
retried, with the same `event.id`, so use it to skip duplicates.

**Rolling a secret.** For 24 hours after a roll, each request carries one signature per valid secret, so a receiver
holding either secret keeps verifying. To switch over without a gap, pass both:

```rust
let webhook = Webhook::with_secrets([new_secret, old_secret])?;
```

To try a handler locally, the [`stats` CLI](../../cli) runs `stats webhooks listen`, which verifies and prints the
events posted to it.

### Subscribing profiles

An endpoint receives events for the profiles subscribed to it. Subscribe players as your bot meets them, with a secret
key holding the `webhooks` scope:

```rust
use futures::TryStreamExt;
use statscc::resources::WebhookProfilesBody;

let endpoints = statscc.webhooks().list().await?;
let endpoint = &endpoints[0];

let added = statscc.webhooks().profiles().add(&endpoint.id, WebhookProfilesBody::new([profile_id])).await?;
println!("{} added, {} already subscribed", added.added, added.already_subscribed);

let mut subscriptions = statscc.webhooks().profiles().list(&endpoint.id).items();
while let Some(subscription) = subscriptions.try_next().await? {
	println!("{} since {}", subscription.profile_id, subscription.created_at);
}

statscc.webhooks().profiles().remove(&endpoint.id, WebhookProfilesBody::new([profile_id])).await?;
```

`add` and `remove` take at most 100 ids a call. Passing the plan's subscription cap returns `Error::Conflict` with kind
`subscription_limit_reached` and adds none.

## Types

Every schema of the API is a type in `statscc::types` under its OpenAPI name, such as `FullProfileEntity` and
`MatchDetailsEntity`, generated by `cargo generate` from [`openapi/siege.json`](../../openapi/siege.json). Ids and
timestamps are the `String`s the API sends. The webhook subscription routes and event bodies are not in the document
yet, so their types are written by hand from the developer platform spec.

## Development

```sh
cargo generate --check   # the generated types match openapi/siege.json
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

After refreshing `openapi/siege.json`, run `cargo generate` and commit the document and `src/generated.rs` together.

## License

MIT
