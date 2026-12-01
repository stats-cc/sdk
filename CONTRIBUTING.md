# Contributing

## The OpenAPI document

`openapi/siege.json` is the document the Siege API serves at `https://api.stats.cc/siege/openapi.json`, pinned in a
form a diff can be read in. The API serves one compact line with keys in the order its structs declare them, so the
refresh script writes the same document with object keys sorted at every depth, array order kept, a two-space indent
and one trailing newline. Nothing else is changed, and a refresh touches only the lines the API changed. Every package
generates its types from it and never copies a type by hand. Refresh it with:

```sh
node scripts/refresh-openapi.mjs                 # from production
node scripts/refresh-openapi.mjs <url>           # from another deployment, such as a local siege-api
node scripts/refresh-openapi.mjs --check         # exit 1 when the pinned copy differs from production
```

`--check` compares the served document in that same form, so key order and whitespace never count as a difference.
Never edit or reformat the pinned copy by hand: `oxfmt` skips `openapi/`, and the script is the only thing that writes
it. Then regenerate each package's types and commit the document and the generated files together. Each package's CI
fails when its generated types are stale.

The document describes the API's routes, not the requests stats.cc sends to a webhook endpoint, so the webhook event
bodies are the one set of types written by hand, from §10 of the developer platform spec in `stats-cc-backend`,
`docs/planning/developer-platform/SPEC.md`, and the sample bodies the webhooks service tests pin. Everything else,
the webhook subscription routes included, is generated. Where a package guessed differently from the document, the
document wins.

## Adding a package

A package adds only its own directory and its own workflow:

- `packages/<language>/` or `cli/`, with its manifest, lockfile, README, a copy of `LICENSE`, and its own lint, format
  and test setup
- `.github/workflows/<package>.yml`, path-filtered to its directory, `openapi/**` and itself

The root holds only what every package shares: this file, the license, `.editorconfig`, `.gitattributes`, the OpenAPI
document and its refresh script, and `oxfmt` for Markdown, JSON, YAML and the TypeScript package (`bun run format`).
Add an `ignorePatterns` entry to `.oxfmtrc.json` for anything a package formats with its own tool.

## Conventions every SDK shares

Each SDK reads like its language, and agrees with the others on everything below, so a developer moving between them
finds the same names and the same behavior. TypeScript names are given; Python and Rust use their own casing
(`get_by_username`, `request_update`).

**Client.** One client, `StatsCC` (Python adds `AsyncStatsCC`). The API key, secret or publishable, is the first
argument and the other options follow it, as in `new StatsCC("scc_...", { timeout })` in TypeScript,
`StatsCC("scc_...", timeout=...)` in Python, and in Rust `StatsCC::new("scc_...")` or `StatsCC::builder()` for the
other options. Without a key each reads `STATSCC_API_KEY` (Rust through `StatsCC::from_env()`). Defaults:

| Option          | Default                                                                 |
| --------------- | ----------------------------------------------------------------------- |
| API key         | `STATSCC_API_KEY`, or none: only webhook verification works without one |
| `baseURL`       | `STATSCC_BASE_URL`, then `https://api.stats.cc/siege`                   |
| `timeout`       | 30 s per attempt, a timed-out attempt being retried                     |
| `maxRetries`    | 2                                                                       |
| `maxRetryDelay` | 60 s: a longer `Retry-After` throws at once                             |
| `headers`       | none                                                                    |

Requests send `x-api-key`, and outside a browser `user-agent: stats-cc-sdk-<language>/<version>`. Each call takes
per-request `timeout`, `maxRetries`, `headers` and a cancellation signal.

**Resources and methods.** One method per operation, grouped by the document's tags. Path parameters are positional;
query parameters and bodies keep the API's `snake_case` field names. Parameter, body and response types are the
generated ones under their OpenAPI names, such as `WebhookEntity` and `WebhookProfilesBody`. An array query parameter
is sent as the document's default form style has it, once per item: `tags=Y8S3,Y8S4&tags=rarity_legendary`.

| Resource        | Methods                                                                                                                                                                                  |
| --------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `config`        | `get`, `objects`                                                                                                                                                                         |
| `profiles`      | `get`, `getByUsername`, `getByVanity`, `search`, `batch`, `getSummary`, `listMatches`, `listEncounters`, `listMaps`, `listOperators`, `listDatacenters`, `listSessions`, `requestUpdate` |
| `matches`       | `get`, `batch`, `listRecent`                                                                                                                                                             |
| `leaderboards`  | `getRanked`, `getStandard`, `getLevel`, `getMode`, `getPlaylist`                                                                                                                         |
| `distributions` | `getRanks`                                                                                                                                                                               |
| `bans`          | `getTimeline`                                                                                                                                                                            |
| `items`         | `search`, `get`                                                                                                                                                                          |
| `webhooks`      | `list`, `verify`, and `profiles.list`, `profiles.add`, `profiles.remove`                                                                                                                 |

**Errors.** A base `StatsCCError`. A non-2xx response is an `APIError` with `status`, `kind`, `message`, `requestId`
(the body's `request_id`, else the `x-request-id` header), headers, body, and rate-limit and quota state. Subclasses:

| Class                   | Status and kind                           |
| ----------------------- | ----------------------------------------- |
| `BadRequestError`       | 400                                       |
| `ValidationError`       | 400 `validation_failure`, `issues`        |
| `AuthenticationError`   | 401                                       |
| `PermissionDeniedError` | 403                                       |
| `MissingScopeError`     | 403 `missing_scope`                       |
| `NotFoundError`         | 404, such as `unknown_webhook`            |
| `ConflictError`         | 409, such as `subscription_limit_reached` |
| `RateLimitError`        | 429 `rate_limited`, `retryAfter`          |
| `QuotaExceededError`    | 429 `quota_exceeded`, `retryAfter`        |
| `InternalServerError`   | 5xx                                       |

Plus `APIConnectionError`, `APITimeoutError` (a subclass of it), a user-abort error where the language has one, and
`WebhookVerificationError`. Any other status, such as `413 payload_too_large`, is a plain `APIError`. Rust has one
`Error` enum whose variants drop the suffix: `Error::NotFound`, `Error::RateLimit`, `Error::Connection`,
`Error::Timeout`.

`403 profile_not_allowed` has no class of its own. Each README's Errors section says what it means: the application is
restricted to certain profiles and the request reached another. A sandbox application is always restricted, to its
test profiles (at most 5, added in the developer dashboard). Under any restriction, profile search finds only the listed
profiles, and recent matches are refused.

**Ids.** An id the developer platform hands out is a prefix and a 26-character Crockford ULID in lowercase, such as
`wh_01jcq7w8zk5m3n4p6r8t0v2x4z`. Three reach an SDK: `req_` for a request (`x-request-id` and an error body's
`request_id`), `wh_` for a webhook endpoint and `evt_` for a webhook event. Profile and match ids are UUIDs. The API
issues a request's id itself and ignores one a client sends, and `x-request-id` is the only id header a response
carries. An SDK never parses or checks an id: it sends what it was given, and the API answers `400 validation_failure`
with an `invalid_id` issue for a malformed one, reading the ULID in either case. Each id has a named type: `RequestId`
and `WebhookId`, which the document names as schemas, and `WebhookEventId`, written by hand because only a webhook
request carries it. All three are string aliases in TypeScript and Python. In Rust the first two are the newtypes over
`String` the generator gives a schema the document names, the webhook methods taking a `WebhookId`, and `WebhookEventId`
is a `String` alias. None is parsed as a `Uuid`.

**Retries.** Retry `429 rate_limited`, any 5xx, timeouts and connection failures, up to `maxRetries`. Wait
`Retry-After` (seconds or an HTTP date) when sent, otherwise back off 0.5 s, 1 s, 2 s and so on up to 8 s, jittered down
by up to a quarter. A `Retry-After` past `maxRetryDelay` throws without waiting. Never retry `quota_exceeded`, though
it carries `Retry-After` too: the seconds until its window resets, read as `retryAfter`. The API answers `503 timeout` to a
request it could not finish in 10 s, inside the client's `timeout`, and that is retried as any 5xx. A 5xx or a 429 is
not charged against the quota, so the READMEs say a retry costs only when it succeeds.

**Response state.** The client keeps the latest response's `status`, `requestId`, `rateLimit` (`limit`, `remaining`,
`reset` in seconds, from `RateLimit-*`) and `quota` (`limit`, `remaining`, `resetAt`, from `x-quota-*`), each null when
the headers are absent, as types named `RateLimit`, `Quota` and `ResponseMeta`. A per-call form returns the body with
the same state.

**Pagination.** Awaiting a list call gives one page; iterating walks every item. Page-numbered lists (items,
leaderboards) advance `page` until `pagination.total_pages`. Match history passes the last match's id as `before` and
stops at a page shorter than `limit` (20 by default). Webhook subscriptions follow `next_cursor` until null,
sending no `cursor` for the first page.

**Unknown values.** The API may add a value to any enum a response carries, and an older SDK still decodes it, while
matching on the known values stays exhaustive. Rust gives every generated string enum an `Unknown(String)` variant
holding what was sent, and a tagged union an `Unknown` variant, with no `#[non_exhaustive]`. TypeScript and Python
type the field as the closed union or `Literal` the document lists, and pass a new value through as the string the
API sent rather than refusing the response.

**Webhooks.** `verify` takes the raw body, the headers and one or more secrets, and returns the typed event:

- read `webhook-id`, `webhook-timestamp` and `webhook-signature`, case-insensitively, and refuse a request missing one
- `webhook-id` is the event's `id`, `evt_` and a ULID, repeated on every retry of the same event, so a receiver skips
  duplicates by it
- refuse a timestamp more than `tolerance` seconds (default 300) from now in either direction
- the HMAC-SHA256 key is the base64 after `whsec_`, the signed content is `{id}.{timestamp}.{body}` over the raw bytes
- the header holds space-separated `v1,<base64>` signatures, one per valid secret during a roll; accept a request when
  any `v1` signature matches any secret, compared in constant time, and ignore other versions
- events are `match.ended` and `profile.updated`, discriminated on `type`. An event of another type is returned
  rather than refused: Rust's `WebhookEventData::Unknown`, Python's `UnknownWebhookEvent`, and in TypeScript the body
  as received, so a handler keeps a default branch
- `match.ended` carries `scores`, each team's score indexed by a profile's `team`. `rank_points_change` is left
  out outside ranked, and `profile.updated` leaves out `level` while the game has reported none

**READMEs.** Each package README has the same sections in the same order: Install, Quickstart, Configuration,
Resources, Per-request options, Errors, Retries, Rate limits and quota, Pagination, Webhooks (Verifying requests,
Subscribing profiles), Types, Development, License. A package adds a section only for what its language needs, such
as Runtimes in TypeScript.

## Commits and pull requests

Commit messages are one line, `type(scope): description`, with types `feat fix refactor docs test chore perf style`
and the package name as the scope (`typescript`, `python`, `rust`, `cli`), or `repo` for the root. Open pull requests as
drafts. Every check in the package's workflow passes before a merge.

Releases are not set up yet. Nothing is published from this repo until they are.
