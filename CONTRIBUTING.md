# Contributing

Every package in this repo stands alone: you can set up, generate, check and test one without reading the others. The
rules for code style, tests, commits and pull requests are in [AGENTS.md](AGENTS.md), which coding agents read too, and
the testing rules in full in [.agents/rules/testing.md](.agents/rules/testing.md).

## Setup

### The root

The root holds the OpenAPI document, the repo checks and the git hooks. It needs:

- [bun](https://bun.sh) 1.4.2, the version `package.json` pins in `packageManager`
- Node 20.12 or newer, for the scripts in `scripts/`
- [typos](https://github.com/crate-ci/typos) 1.50.2, from its releases or `cargo install typos-cli@1.50.2 --locked`
- Docker, for actionlint, which runs from its pinned image

```sh
bun install          # also installs the commit-msg hook
bun run fix          # sync the agent files, then format
bun run check        # format, lint the scripts, spelling, agent files and workflows, as CI runs them
```

| Script                   | What it does                                                                         |
| ------------------------ | ------------------------------------------------------------------------------------ |
| `format`, `format:check` | oxfmt over Markdown, JSON, YAML and the TypeScript package                           |
| `lint`                   | oxlint over `scripts/`                                                               |
| `typos:check`            | spelling in American English, from `typos.toml`                                      |
| `agents:sync`            | copies `.agents/rules` and `.agents/skills` into `.claude/`                          |
| `agents:check`           | fails when the `.claude/` copies differ from `.agents/`                              |
| `actionlint:check`       | lints `.github/workflows/` with actionlint and the shellcheck it runs on each script |
| `openapi:refresh`        | rewrites `openapi/siege.json` from the API, as [below](#the-openapi-document)        |
| `openapi:check`          | fails when the pinned document differs from production                               |

### A package

Each package runs from its own directory with its own toolchain. Its workflow in `.github/workflows/` runs the same
commands with the exact versions and matrices, and its README's Development section says more about its layout.

**TypeScript**, `packages/typescript`: bun 1.4.2 and Node 20 or newer.

```sh
bun install
bun run generate     # src/generated/ from openapi/siege.json
bun run test         # vitest
bun run check        # generate:check, lint, test, build, test:types, test:smoke, test:package
```

oxlint lints it from its own `.oxlintrc.json`, and the root's `bun run format` formats it.

**Python**, `packages/python`: [uv](https://docs.astral.sh/uv/) 0.13.7, which installs Python itself. The package
supports Python 3.11 to 3.15.

```sh
uv sync
uv run python scripts/generate.py    # src/statscc/types/siege.py and params.py, --check to compare
uv run pytest
uv run ruff check --fix && uv run ruff format
uv run mypy && uv run pyright
```

**Rust**, `packages/rust`: stable Rust with rustfmt and clippy. The `statscc` crate builds on Rust 1.88, which CI
checks. `cargo test` also compiles every Rust sample in the README as a doc test.

```sh
cargo generate                       # src/generated.rs, through the codegen crate, --check to compare
cargo test --workspace
cargo fmt --all
cargo clippy --workspace --all-targets
cargo doc --no-deps
cargo +1.88 check --package statscc --locked   # the minimum supported Rust version
```

**CLI**, `cli`: stable Rust with rustfmt and clippy. It builds on `packages/rust` by path and generates nothing of its
own.

```sh
cargo test
cargo fmt
cargo clippy --all-targets
```

**Go**, `packages/go`: Go 1.23 or newer, and [golangci-lint](https://golangci-lint.run) v2.15.0. The generator is its
own module in `codegen/`, so its dependencies never reach the SDK's `go.mod`.

```sh
go generate                          # generated.go, and each params struct's query encoding
go test -race ./...
gofmt -w .
go vet ./...
golangci-lint run
```

`-race` needs cgo and a C compiler, so on Windows run it in a container from the repo root:
`docker run --rm -v "$PWD:/src" -w /src/packages/go golang:1.27 go test -race ./...`. The generator writes the query
encoding of every params struct along with the types, so a new operation needs no hand-written query code.

Every generator takes `--check` (`bun run generate:check`, `uv run python scripts/generate.py --check`,
`cargo generate --check`, `go run -C codegen . --check`), which fails when the committed output is stale.

## The OpenAPI document

`openapi/siege.json` is the document the Siege API serves at `https://api.stats.cc/siege/openapi.json`, pinned in a form
a diff can be read in. The API serves one compact line with keys in the order its structs declare them, so the refresh
script writes the same document with object keys sorted at every depth, array order kept, a two-space indent and one
trailing newline. Nothing else is changed, and a refresh touches only the lines the API changed. Every package generates
its types from it and never copies a type by hand.

```sh
bun run openapi:refresh                  # from production
bun run openapi:refresh <url>            # from another deployment, such as a local siege-api
bun run openapi:check                    # exit 1 when the pinned copy differs from production
```

`openapi:check` compares the served document in that same form, so key order and whitespace never count as a difference.
Never edit or reformat the pinned copy by hand: oxfmt and typos skip `openapi/`, and the script is the only thing that
writes it. After a refresh, regenerate every package and commit the document and the generated files together. Each
package's CI fails when its generated types are stale.

The document describes the API's routes, not the requests stats.cc sends to a webhook endpoint, so the webhook event
bodies are the one set of types written by hand, from what the stats.cc webhooks service sends. Each package's tests
verify deliveries captured from that service, so a type that drifts from a real body fails there. Everything else, the
webhook subscription routes included, is generated. Where a package guessed differently from the document, the document
wins.

## Adding an endpoint

An endpoint lands in the API first, then in every SDK, so the SDKs never describe a route the API does not serve.

1. **Refresh the document.** Once the route is deployed, run `bun run openapi:refresh`. To work ahead of a deploy, run
   the API locally from `stats-cc-backend` and pass its URL, then refresh from production again before merging
2. **Regenerate every package** with the commands above, and commit the document and every package's generated files
   together as one `chore(repo)` commit
3. **Write the method** in each SDK, in the resource file for the operation's tag, named as the
   [shared conventions](#conventions-every-sdk-shares) name it, with path parameters positional and the generated
   parameter, body and response types:

    | Package    | Resource file                                                  |
    | ---------- | -------------------------------------------------------------- |
    | TypeScript | `src/resources/<tag>.ts`                                       |
    | Python     | `src/statscc/resources/<tag>.py`, the sync and async resources |
    | Rust       | `src/resources/<tag>.rs`                                       |
    | Go         | `<tag>.go`                                                     |

    A list operation also gets the iterator its pagination style calls for. Go's query encoding comes from the
    generator, so its method only passes the params struct on

4. **Test it** in the package's resource tests: serve the document's example for the operation, then assert the request
   the client sent (method, path, query and body) and the value it returned. Capture a real response as a fixture for
   anything the example does not cover, as the [testing rules](.agents/rules/testing.md) describe
5. **Document it** in each package README's Resources section, and add the method to the table under
   [Resources and methods](#conventions-every-sdk-shares) below. When the CLI should expose it, add the command in
   `cli/` with its own test and a line in the CLI's README
6. **Commit each package on its own**, such as `feat(python): add profiles.list_teammates`, with its test and docs, and
   open the pull request with `Fixes BE-<n>` in its body

## Adding a package

A package adds only its own directory and its own workflow:

- `packages/<language>/`, with its manifest, lockfile, README, a copy of `LICENSE`, and its own lint, format and test
  setup
- `.github/workflows/<language>.yml`, path-filtered to its directory, `openapi/**` and itself
- `.agents/rules/<language>-style.md`, its style rules, listed in [AGENTS.md](AGENTS.md#code-style)
- its name as a commit scope in `.config/commit-msg.sh`, and a row in the tables above and in `README.md`

Add an `ignorePatterns` entry to `.oxfmtrc.json` for anything a package formats with its own tool.

## Conventions every SDK shares

Each SDK reads like its language, and agrees with the others on everything below, so a developer moving between them
finds the same names and the same behavior. TypeScript names are given; Python, Rust and Go use their own casing
(`get_by_username`, `request_update` and `GetByUsername`, `RequestUpdate`).

**Client.** One client, `StatsCC` (Python adds `AsyncStatsCC`, and Go names it `statscc.Client`). The API key, secret or
publishable, is the first argument and the other options follow it, as in `new StatsCC("scc_...", { timeout })` in
TypeScript, `StatsCC("scc_...", timeout=...)` in Python, in Rust `StatsCC::new("scc_...")` or `StatsCC::builder()` for
the other options, and in Go `statscc.NewClient("scc_...", statscc.WithTimeout(...))`. Without a key each reads
`STATSCC_API_KEY` (Rust through `StatsCC::from_env()`, Go when the key is empty). Defaults:

| Option          | Default                                                                 |
| --------------- | ----------------------------------------------------------------------- |
| API key         | `STATSCC_API_KEY`, or none: only webhook verification works without one |
| `baseURL`       | `STATSCC_BASE_URL`, then `https://api.stats.cc/siege`                   |
| `timeout`       | 30 s per attempt, a timed-out attempt being retried                     |
| `maxRetries`    | 2                                                                       |
| `maxRetryDelay` | 60 s: a longer `Retry-After` throws at once, and the backoff ignores it |
| `headers`       | none                                                                    |

Requests send `x-api-key`, and outside a browser `user-agent: stats-cc-sdk-<language>/<version>`. Each call takes
per-request `timeout`, `maxRetries`, `headers` and a cancellation signal.

**Resources and methods.** One method per operation, grouped by the document's tags. Path parameters are positional;
query parameters and bodies keep the API's `snake_case` field names. Parameter, body and response types are the
generated ones under their OpenAPI names, such as `WebhookEntity` and `WebhookProfilesBody`. An array query parameter is
sent as the document's default form style has it, once per item: `tags=Y8S3,Y8S4&tags=rarity_legendary`.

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
`Error::Timeout`. Go has one `*APIError` with a sentinel per class, matched with `errors.Is` (`statscc.ErrNotFound`), an
`ErrorKind` constant per documented kind that `errors.Is` matches too, and `*ConnectionError`, `*TimeoutError`,
`*DecodeError`, `*ConfigError` and `*WebhookVerificationError`.

`403 profile_not_allowed` has no class of its own. Each README's Errors section says what it means: the application is
restricted to certain profiles and the request reached another. A sandbox application is always restricted, to its test
profiles (at most 5, added in the developer dashboard). Under any restriction, profile search finds only the listed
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
is a `String` alias. Go names them `RequestID`, `WebhookID` and `WebhookEventID`, each its own string type. None is
parsed as a `Uuid`.

**Retries.** Retry `429 rate_limited`, any 5xx, timeouts and connection failures, up to `maxRetries`. Wait `Retry-After`
(seconds or an HTTP date) when sent, otherwise back off 0.5 s, 1 s, 2 s and so on up to 8 s, jittered down by up to a
quarter. `maxRetryDelay` caps only a `Retry-After` the server sent: one past it throws without waiting. The SDK's own
backoff is never compared against `maxRetryDelay` or shortened by it, so a `maxRetryDelay` below the backoff still
retries on the backoff. Never retry `quota_exceeded`, though it carries `Retry-After` too: the seconds until its window
resets, read as `retryAfter`. The API answers `503 timeout` to a request it could not finish in 10 s, inside the
client's `timeout`, and that is retried as any 5xx. A 5xx or a 429 is not charged against the quota, so the READMEs say
a retry costs only when it succeeds.

**Response state.** The client keeps the latest response's `status`, `requestId`, `rateLimit` (`limit`, `remaining`,
`reset` in seconds, from `RateLimit-*`) and `quota` (`limit`, `remaining`, `resetAt`, from `x-quota-*`), each null when
the headers are absent, as types named `RateLimit`, `Quota` and `ResponseMeta`. A per-call form returns the body with
the same state.

**Pagination.** Awaiting a list call gives one page; iterating walks every item. Page-numbered lists (items,
leaderboards) advance `page` until `pagination.total_pages`. Match history passes the last match's id as `before` and
stops at a page shorter than `limit` (20 by default). Webhook subscriptions follow `next_cursor` until null, sending no
`cursor` for the first page.

**Unknown values.** The API may add a value to any enum a response carries, and an older SDK still decodes it, while
matching on the known values stays exhaustive. Rust gives every generated string enum an `Unknown(String)` variant
holding what was sent, and a tagged union an `Unknown` variant, with no `#[non_exhaustive]`. TypeScript and Python type
the field as the closed union or `Literal` the document lists, and pass a new value through as the string the API sent
rather than refusing the response. Go's enums are string types with a constant per known value, which hold any value
sent.

**Webhooks.** `verify` takes the raw body, the headers and one or more secrets, and returns the typed event:

- read `webhook-id`, `webhook-timestamp` and `webhook-signature`, case-insensitively, and refuse a request missing one
- `webhook-id` is the event's `id`, `evt_` and a ULID, repeated on every retry of the same event, so a receiver skips
  duplicates by it
- refuse a timestamp more than `tolerance` seconds (default 300) from now in either direction
- the HMAC-SHA256 key is the base64 after `whsec_`, the signed content is `{id}.{timestamp}.{body}` over the raw bytes
- the header holds space-separated `v1,<base64>` signatures, one per valid secret during a roll; accept a request when
  any `v1` signature matches any secret, compared in constant time, and ignore other versions
- a signature-only check runs the same header, timestamp and signature checks and leaves the body unparsed, for a
  receiver that parses or forwards it itself: `verifyWebhookSignature` and `webhooks.verifySignature` in TypeScript and
  `verify_signature` and `webhooks.verify_signature` in Python, which return the body's bytes, and
  `Webhook::verify_signature` in Rust and `(*Webhook).VerifySignature` in Go, which return only whether it verified.
  Each takes `now` as `verify` does
- events are `match.ended` and `profile.updated`, discriminated on `type`. An event of another type is returned rather
  than refused: Rust's `WebhookEventData::Unknown`, Python's `UnknownWebhookEvent`, Go's `*UnknownEventData`, and in
  TypeScript the body as received, so a handler keeps a default branch
- `match.ended` carries `scores`, each team's score indexed by a profile's `team`. `rank_points_change` is left out
  outside ranked, and `profile.updated` leaves out `level` while the game has reported none

**READMEs.** Each package README has the same sections in the same order: Install, Quickstart, Configuration, Resources,
Per-request options, Errors, Retries, Rate limits and quota, Pagination, Webhooks (Verifying requests, Subscribing
profiles), Types, Development, License. A package adds a section only for what its language needs, such as Runtimes in
TypeScript.

## Commits and pull requests

Commits, pull requests and what runs before a merge follow [AGENTS.md](AGENTS.md#git-and-pull-requests). In short: one
line of `type(scope): description` with the package as the scope, which the commit-msg hook checks, a draft pull
request, and every check in `repo.yml` and the package's workflow passing before a merge.

Releases are not set up yet. Nothing is published from this repo until they are.
