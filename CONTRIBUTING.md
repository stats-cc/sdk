# Contributing

## The OpenAPI document

`openapi/siege.json` is a byte-for-byte copy of the document the Siege API serves at
`https://api.stats.cc/siege/openapi.json`. Every package generates its types from it and never copies a type by hand.
Refresh it with:

```sh
node scripts/refresh-openapi.mjs                 # from production
node scripts/refresh-openapi.mjs <url>           # from another deployment, such as a local siege-api
node scripts/refresh-openapi.mjs --check         # exit 1 when the pinned copy differs from production
```

Then regenerate each package's types and commit the document and the generated files together. Each package's CI
fails when its generated types are stale.

Types the document does not carry yet, such as the webhook subscription routes and the webhook event bodies, are written
by hand from the developer platform spec in `stats-cc-backend`, `docs/planning/developer-platform/SPEC.md`, and marked
as such. They move to generated types once the document carries them.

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

**Client.** One client, `StatsCC` (Python adds `AsyncStatsCC`). Options and defaults:

| Option          | Default                                                 |
| --------------- | ------------------------------------------------------- |
| `apiKey`        | `STATSCC_API_KEY`, or none: the open routes need no key |
| `baseURL`       | `STATSCC_BASE_URL`, then `https://api.stats.cc/siege`   |
| `timeout`       | 30 s per attempt, a timed-out attempt being retried     |
| `maxRetries`    | 2                                                       |
| `maxRetryDelay` | 60 s: a longer `Retry-After` throws at once             |
| `headers`       | none                                                    |

Requests send `x-api-key`, and outside a browser `user-agent: stats-cc-sdk-<language>/<version>`. Each call takes
per-request `timeout`, `maxRetries`, `headers` and a cancellation signal.

**Resources and methods.** One method per operation, grouped by the document's tags. Path parameters are positional;
query parameters and bodies keep the API's `snake_case` field names.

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

| Class                   | Status and kind                    |
| ----------------------- | ---------------------------------- |
| `BadRequestError`       | 400                                |
| `ValidationError`       | 400 `validation_failure`, `issues` |
| `AuthenticationError`   | 401                                |
| `PermissionDeniedError` | 403                                |
| `MissingScopeError`     | 403 `missing_scope`                |
| `NotFoundError`         | 404                                |
| `ConflictError`         | 409                                |
| `RateLimitError`        | 429 `rate_limited`, `retryAfter`   |
| `QuotaExceededError`    | 429 `quota_exceeded`               |
| `InternalServerError`   | 5xx                                |

Plus `APIConnectionError`, `APITimeoutError` (a subclass of it), a user-abort error where the language has one, and
`WebhookVerificationError`.

**Retries.** Retry `429 rate_limited`, any 5xx, timeouts and connection failures, up to `maxRetries`. Wait
`Retry-After` (seconds or an HTTP date) when sent, otherwise back off 0.5 s, 1 s, 2 s and so on up to 8 s, jittered down
by up to a quarter. A `Retry-After` past `maxRetryDelay` throws without waiting. Never retry `quota_exceeded`.

**Response state.** The client keeps the latest response's `status`, `requestId`, `rateLimit` (`limit`, `remaining`,
`reset` in seconds, from `RateLimit-*`) and `quota` (`limit`, `remaining`, `resetAt`, from `x-quota-*`), each null when
the headers are absent. A per-call form returns the body with the same state.

**Pagination.** Awaiting a list call gives one page; iterating walks every item. Page-numbered lists (items,
leaderboards) advance `page` until `pagination.total_pages`. Match history passes the last match's id as `before` and
stops at a page shorter than `limit` (20 by default). Webhook subscriptions follow `next_cursor` until null.

**Webhooks.** `verify` takes the raw body, the headers and one or more secrets, and returns the typed event:

- read `webhook-id`, `webhook-timestamp` and `webhook-signature`, case-insensitively, and refuse a request missing one
- refuse a timestamp more than `tolerance` seconds (default 300) from now in either direction
- the HMAC-SHA256 key is the base64 after `whsec_`, the signed content is `{id}.{timestamp}.{body}` over the raw bytes
- the header holds space-separated `v1,<base64>` signatures, one per valid secret during a roll; accept a request when
  any `v1` signature matches any secret, compared in constant time, and ignore other versions
- events are `match.completed` and `profile.updated`, discriminated on `type`

## Commits and pull requests

Commit messages are one line, `type(scope): description`, with types `feat fix refactor docs test chore perf style`
and the package name as the scope (`typescript`, `python`, `rust`, `cli`), or `repo` for the root. Open pull requests as
drafts. Every check in the package's workflow passes before a merge.

Releases are not set up yet. Nothing is published from this repo until they are.
