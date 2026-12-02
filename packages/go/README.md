# statscc

The Go SDK for the [stats.cc](https://stats.cc) Rainbow Six Siege API: one client on `net/http` with a method per
operation, typed errors, automatic retries, pagination as iterators and webhook signature verification. It needs Go 1.23
or later and depends on nothing outside the standard library.

Its types are generated from the API's OpenAPI document, so every parameter and response field matches the API.

## Install

```sh
go get github.com/stats-cc/sdk/packages/go
```

```go
import statscc "github.com/stats-cc/sdk/packages/go"
```

## Quickstart

```go
package main

import (
	"context"
	"fmt"
	"log"

	statscc "github.com/stats-cc/sdk/packages/go"
)

func main() {
	ctx := context.Background()
	client := statscc.NewClient("scc_...")

	profile, err := client.Profiles.GetByUsername(ctx, "pc", "Nordwind", nil)
	if err != nil {
		log.Fatal(err)
	}

	fmt.Println(profile.Username, "is level", profile.Level)

	params := &statscc.GetProfileMatchesParams{Playlist: "ranked", Limit: statscc.Ptr[int32](5)}
	matches, err := client.Profiles.ListMatches(ctx, profile.ID, params)
	if err != nil {
		log.Fatal(err)
	}

	for _, match := range matches {
		fmt.Println(match.Map, match.PlayerSummary.Kills, "kills")
	}
}
```

Response fields are Go names for the API's own, such as `PlayerSummary` for `player_summary`, so the
[API reference](https://developers.stats.cc) reads the same as your code. Game concepts come back as slugs, which
`client.Config.Get` resolves to display names.

## Configuration

```go
client := statscc.NewClient(
	// empty reads the STATSCC_API_KEY environment variable
	"scc_...",
	// defaults to STATSCC_BASE_URL, then this
	statscc.WithBaseURL("https://api.stats.cc/siege"),
	// per attempt, and a timed-out attempt is retried
	statscc.WithTimeout(30*time.Second),
	// retries of a 429, a 5xx, a timeout or a connection failure
	statscc.WithMaxRetries(2),
	// the longest Retry-After worth waiting out
	statscc.WithMaxRetryDelay(60*time.Second),
	// sent with every request
	statscc.WithHeader("x-my-header", "value"),
	// defaults to stats-cc-sdk-go/<version>
	statscc.WithUserAgent("my-bot/1.0"),
	// defaults to http.DefaultClient
	statscc.WithHTTPClient(&http.Client{Transport: transport}),
)
```

`NewClient` takes the API key, a secret key or a publishable one (`scc_pub_...`), and options for everything else. An
empty key reads `STATSCC_API_KEY`. Every route needs an API key. Webhook verification needs none, so pass
`statscc.WithoutAPIKey()` for a client used only to verify webhooks, and it sends none even when `STATSCC_API_KEY` is
set.

A `*Client` holds no per-call state and is safe for concurrent use, so create one and share it. Options are checked when
a request is made, so an invalid base URL or header returns a `*statscc.ConfigError` from each call.

## Resources

Every public operation is one method, grouped by resource. The first argument is a `context.Context`, then the path
parameters in order. Query parameters are a generated `<Operation>Params` struct, such as `GetProfileMatchesParams`:
passed by value when the operation requires some, and as a pointer, `nil` for none, when every one is optional. Optional
fields are pointers, which `statscc.Ptr` fills.

| Method                                                        | Route                                         | Scope                 |
| ------------------------------------------------------------- | --------------------------------------------- | --------------------- |
| `Config.Get(ctx, *ConfigParams)`                              | `GET /v2/config`                              |                       |
| `Config.Objects(ctx, *ConfigParams)`                          | `GET /v2/config/objects`                      |                       |
| `Profiles.Get(ctx, id, *GetProfileParams)`                    | `GET /v2/profiles/{profile_id}`               | `profiles`            |
| `Profiles.GetByUsername(ctx, platform, username, *Params)`    | `GET /v2/profiles/{platform_slug}/{username}` | `profiles`            |
| `Profiles.GetByVanity(ctx, name, *Params)`                    | `GET /v2/profiles/vanity/{name}`              | `profiles`            |
| `Profiles.Search(ctx, SearchProfilesParams)`                  | `GET /v2/profiles/search`                     | `profiles`            |
| `Profiles.Batch(ctx, BatchProfilesBody)`                      | `POST /v2/profiles/batch`                     | `profiles`            |
| `Profiles.GetSummary(ctx, id, *Params)`                       | `GET /v2/profiles/{profile_id}/summary`       | `profiles`            |
| `Profiles.ListMatches(ctx, id, *Params)`                      | `GET /v2/profiles/{profile_id}/matches`       | `profiles`, `matches` |
| `Profiles.ListEncounters(ctx, id, *Params)`                   | `GET /v2/profiles/{profile_id}/encounters`    | `profiles`, `matches` |
| `Profiles.ListMaps(ctx, id, *Params)`                         | `GET /v2/profiles/{profile_id}/maps`          | `profiles`            |
| `Profiles.ListOperators(ctx, id, *Params)`                    | `GET /v2/profiles/{profile_id}/operators`     | `profiles`            |
| `Profiles.ListDatacenters(ctx, id, *Params)`                  | `GET /v2/profiles/{profile_id}/datacenters`   | `profiles`            |
| `Profiles.ListSessions(ctx, id)`                              | `GET /v2/profiles/{profile_id}/sessions`      | `profiles`            |
| `Profiles.RequestUpdate(ctx, id)`                             | `POST /v2/profiles/{profile_id}/update`       | `profiles:update`     |
| `Matches.Get(ctx, id)`                                        | `GET /v2/matches/{match_id}`                  | `matches`             |
| `Matches.Batch(ctx, BatchMatchesBody)`                        | `POST /v2/matches/batch`                      | `matches`             |
| `Matches.ListRecent(ctx)`                                     | `GET /v2/matches/recent`                      | `matches`             |
| `Leaderboards.GetRanked(ctx, GetRankedLeaderboardParams)`     | `GET /v2/leaderboards/ranked`                 | `leaderboards`        |
| `Leaderboards.GetStandard(ctx, GetStandardLeaderboardParams)` | `GET /v2/leaderboards/standard`               | `leaderboards`        |
| `Leaderboards.GetLevel(ctx, GetLevelLeaderboardParams)`       | `GET /v2/leaderboards/level`                  | `leaderboards`        |
| `Leaderboards.GetMode(ctx, mode, GetModeLeaderboardParams)`   | `GET /v2/leaderboards/modes/{mode}`           | `leaderboards`        |
| `Leaderboards.GetPlaylist(ctx, playlist, Params)`             | `GET /v2/leaderboards/playlists/{playlist}`   | `leaderboards`        |
| `Distributions.GetRanks(ctx, *GetRankDistributionParams)`     | `GET /v2/distributions/ranks`                 | `leaderboards`        |
| `Bans.GetTimeline(ctx, GetBanTimelineParams)`                 | `GET /v2/bans/timeline`                       | `bans`                |
| `Items.Search(ctx, *SearchItemsParams)`                       | `GET /v2/items`                               | `items`               |
| `Items.Get(ctx, id)`                                          | `GET /v2/items/{item_id}`                     | `items`               |
| `Webhooks.List(ctx)`                                          | `GET /v2/webhooks`                            | `webhooks`            |
| `Webhooks.Profiles.List(ctx, webhookID, *Params)`             | `GET /v2/webhooks/{webhook_id}/profiles`      | `webhooks`            |
| `Webhooks.Profiles.Add(ctx, webhookID, WebhookProfilesBody)`  | `PUT /v2/webhooks/{webhook_id}/profiles`      | `webhooks`            |
| `Webhooks.Profiles.Remove(ctx, webhookID, body)`              | `DELETE /v2/webhooks/{webhook_id}/profiles`   | `webhooks`            |
| `Webhooks.Verify(payload, header, secrets...)`                | none, verifies a request you received         |                       |

A slice query field, such as `SearchItemsParams.Tags`, is sent once per item, so
`Tags: []string{"Y8S3,Y8S4", "rarity_legendary"}` asks for legendary items from either season.

A request without a key returns an error matching `statscc.ErrAuthentication`, and a key without the listed scope one
matching `statscc.ErrMissingScope`. Config takes a key with any scopes and never counts against the quota, and
`Config.Get` is not rate limited. `Config.Objects` is, and a key it may not take, such as a revoked application's or one
used outside its allowed addresses, returns an error matching `statscc.ErrPermissionDenied`. A batch counts once against
the quota, whatever the number of ids. Webhook subscriptions need a secret key and never count against the quota.

## Per-request options

Every method takes the same options as `NewClient` after its arguments, and they apply to that call only. The context
cancels the call and any retry still to come, and its deadline bounds the whole call, retries included.

```go
ctx, cancel := context.WithTimeout(ctx, 20*time.Second)
defer cancel()

profile, err := client.Profiles.Get(ctx, profileID, &statscc.GetProfileParams{IncrementViews: statscc.Ptr(false)},
	statscc.WithTimeout(5*time.Second),
	statscc.WithMaxRetries(0),
	statscc.WithHeader("x-app-version", appVersion),
)
```

A call the context cancels returns the context's error, so `errors.Is(err, context.Canceled)` and
`errors.Is(err, context.DeadlineExceeded)` tell those apart from the SDK's own errors.

## Errors

A response outside 2xx is a `*statscc.APIError` with the API's `Kind`, `Message`, `RequestID` and `Status`, plus its
headers, body, and the rate-limit and quota state it disclosed. Match its class with `errors.Is` and a sentinel such as
`statscc.ErrNotFound`, match its kind with `errors.Is` and an `ErrorKind` such as `statscc.KindHiddenProfile`, and read
its fields with `errors.As`:

```go
profile, err := client.Profiles.Get(ctx, profileID, nil)
var apiErr *statscc.APIError
switch {
case err == nil:
	fmt.Println(profile.Username)
case errors.Is(err, statscc.ErrNotFound):
	// the kind is unknown_profile or hidden_profile
	fmt.Println("not found:", errors.Is(err, statscc.KindHiddenProfile))

case errors.Is(err, statscc.ErrQuotaExceeded) && errors.As(err, &apiErr):
	fmt.Println("quota resets in", apiErr.RetryAfter)
case errors.Is(err, statscc.ErrMissingScope):
	// ask for the scope in the developer dashboard
	fmt.Println(err)

case errors.As(err, &apiErr):
	log.Println(apiErr.Status, apiErr.Kind, apiErr.Message, apiErr.RequestID)
default:
	log.Println(err)
}
```

| Sentinel              | When                                                                                         |
| --------------------- | -------------------------------------------------------------------------------------------- |
| `ErrBadRequest`       | 400                                                                                          |
| `ErrValidation`       | 400 `validation_failure`, with `Issues` naming each rejected parameter. Also `ErrBadRequest` |
| `ErrAuthentication`   | 401                                                                                          |
| `ErrPermissionDenied` | 403, such as `application_revoked`, `ip_not_allowed`, `profile_not_allowed`                  |
| `ErrMissingScope`     | 403 `missing_scope`. Also `ErrPermissionDenied`                                              |
| `ErrNotFound`         | 404, such as `unknown_profile` or `unknown_webhook`                                          |
| `ErrConflict`         | 409, such as `profile_update_too_soon` or `subscription_limit_reached`                       |
| `ErrRateLimit`        | 429 `rate_limited`, with `RetryAfter`, once retries run out                                  |
| `ErrQuotaExceeded`    | 429 `quota_exceeded`, with `RetryAfter` until the window resets                              |
| `ErrInternalServer`   | 5xx, such as `503 timeout`, once retries run out                                             |
| `ErrConnection`       | no response, such as a DNS failure: a `*ConnectionError`, or a `*TimeoutError`               |
| `ErrTimeout`          | an attempt ran past its timeout, once retries run out: a `*TimeoutError`                     |

Any other status, such as `413 payload_too_large`, is an `*APIError` that matches its kind and no sentinel. A 2xx body
that is not the documented JSON is a `*DecodeError`, an invalid option a `*ConfigError`, and a webhook request that
fails verification a `*WebhookVerificationError`.

A `403 profile_not_allowed` means the application is restricted to certain profiles and the request reached another. A
sandbox application always is: it reads only its test profiles, at most 5, added in the developer dashboard. Under any
such restriction `Profiles.Search` finds only the listed profiles, `Matches.ListRecent` is refused, and a
`Matches.Batch` holding a match none of them played is refused whole.

The `ErrorKind` constants name every kind the API documents, and the API may add more, so handle an unknown kind by its
status. Quote the request id when you contact support. It is `req_` and a ULID, such as
`req_01jcq7w8zk5m3n4p6r8t0v2x4z`, the same value the response's `x-request-id` header carries.

## Retries

A `429 rate_limited`, a 5xx, a timeout or a connection failure is retried up to `WithMaxRetries` times (2 by default).
The client waits as long as `Retry-After` asks, or backs off from 0.5 s to 8 s with jitter when it is absent. A
`Retry-After` longer than `WithMaxRetryDelay` returns the error at once instead of waiting.

`429 quota_exceeded` is never retried: the quota lasts until its window resets, `apiErr.RetryAfter` from now.

The API answers `503 timeout` to a request it could not finish in 10 seconds, well inside the client's timeout, and the
client retries it like any 5xx. A request answered with a 5xx, a 403 or a 429 is not charged against the quota, so a
retry costs only when it succeeds.

## Rate limits and quota

Responses to a key carry the application's rate bucket and its quota window closest to running out. Read them from the
latest response, or from one call with `statscc.WithResponse`:

```go
if _, err := client.Profiles.Get(ctx, profileID, nil); err != nil {
	log.Fatal(err)
}

if last := client.LastResponse(); last != nil {
	if last.Quota != nil {
		fmt.Println(last.Quota.Remaining, "of", last.Quota.Limit, "left until", last.Quota.ResetAt)
	}

	if last.RateLimit != nil {
		fmt.Println(last.RateLimit.Remaining, "requests left in the bucket, full in", last.RateLimit.Reset)
	}
}

var meta statscc.ResponseMeta
profile, err := client.Profiles.Get(ctx, profileID, nil, statscc.WithResponse(&meta))
```

`WithResponse` fills `meta` whether the call succeeds or returns an `*APIError`. With calls in flight at once, prefer
it: `LastResponse` is whichever response arrived last.

## Pagination

A list method gives one page. Its `All` form, such as `Leaderboards.GetRankedAll`, is an iterator over every item,
fetching the next page as the previous one runs out, and its `Pager` form walks whole pages. `statscc.Collect` gathers
items up to a cap.

```go
params := statscc.GetRankedLeaderboardParams{Stat: "rp", Platform: "pc"}

for entry, err := range client.Leaderboards.GetRankedAll(ctx, params) {
	if err != nil {
		log.Fatal(err)
	}

	fmt.Println(entry.Position, entry.Profile.Username)
}

pager := client.Items.SearchPager(&statscc.SearchItemsParams{Name: statscc.Ptr("black ice")})

for pager.More() {
	page, err := pager.NextPage(ctx)
	if err != nil {
		log.Fatal(err)
	}

	fmt.Println(len(page.Items))
}

// Match history pages backwards through before, stopping at a short page
recent, err := statscc.Collect(client.Profiles.ListMatchesAll(ctx, profileID, nil), 100)
```

| One page                  | Every item                   | Page by page                   |
| ------------------------- | ---------------------------- | ------------------------------ |
| `Leaderboards.Get<Board>` | `Leaderboards.Get<Board>All` | `Leaderboards.Get<Board>Pager` |
| `Items.Search`            | `Items.SearchAll`            | `Items.SearchPager`            |
| `Profiles.ListMatches`    | `Profiles.ListMatchesAll`    | `Profiles.ListMatchesPager`    |
| `Webhooks.Profiles.List`  | `Webhooks.Profiles.ListAll`  | `Webhooks.Profiles.ListPager`  |

Items and leaderboards advance `page` until `pagination.total_pages`. Match history passes the last match's id as
`before` until a page comes back shorter than `limit`, 20 by default. Webhook subscriptions follow `next_cursor` until
it is null, sending no `cursor` for the first page. An iterator stops at the first error, which it yields, and each
`range` over it starts again from the first page.

Each page is a request, and outside the webhook routes counts against the quota, so cap long walks.

## Webhooks

### Verifying requests

stats.cc signs webhook requests by the [Standard Webhooks](https://www.standardwebhooks.com) specification.
`statscc.Webhook` checks the signature against your endpoint's secret and the timestamp against a tolerance, then
returns the typed event. Its `Handler` does that for a `net/http` route, answering 204 once your function returns nil,
400 to a request that fails verification, and 500 when your function fails, so stats.cc retries the event:

```go
webhook, err := statscc.NewWebhook(os.Getenv("STATSCC_WEBHOOK_SECRET"))
if err != nil {
	log.Fatal(err)
}

http.Handle("POST /webhooks/statscc", webhook.Handler(func(ctx context.Context, event *statscc.WebhookEvent) error {
	switch data := event.Data.(type) {
	case *statscc.MatchEndedData:
		fmt.Println(data.MatchID, data.Scores)
	case *statscc.ProfileUpdatedData:
		fmt.Println(data.Username, data.Ranks)
	default:
		// an event type this version does not know yet, as *statscc.UnknownEventData
	}

	return nil
}))
```

To verify by hand, pass the raw body, exactly as it arrived, to `webhook.Verify(payload, r.Header)`: a parsed and
re-encoded one will not verify. `statscc.VerifyWebhook(payload, header, secrets...)` and
`client.Webhooks.Verify(payload, header, secrets...)` do the same in one call. Header names are read case-insensitively.
Requests older or newer than 5 minutes are refused; `webhook.WithTolerance(d)` changes that. A failure is a
`*statscc.WebhookVerificationError` whose `Reason`, such as `statscc.ErrWebhookNoMatchingSignature`, says why.

Answer with a 2xx quickly and do slow work afterwards: a request that fails or takes longer than 10 s is retried, with
the same `event.ID`, so use it to skip duplicates. It is `evt_` and a ULID, such as `evt_01jcq7w8zk5m3n4p6r8t0v2x4z`,
and the `webhook-id` header carries the same value.

**Rolling a secret.** A roll keeps the old secret signing for the grace you choose, none, 1 hour or 24 hours, and until
then each request carries one signature per valid secret, so a receiver holding either secret keeps verifying. To switch
over without a gap, pass both:

```go
webhook, err := statscc.NewWebhook(newSecret, oldSecret)
```

To try a handler locally, the [`stats` CLI](../../cli) runs `stats webhooks listen`, which verifies and prints the
events posted to it.

### Subscribing profiles

An endpoint receives events for the profiles subscribed to it. Subscribe players as your bot meets them, with a secret
key holding the `webhooks` scope:

```go
endpoints, err := client.Webhooks.List(ctx)
if err != nil {
	log.Fatal(err)
}

endpoint := endpoints[0]

body := statscc.WebhookProfilesBody{ProfileIDs: []string{profileID}}
added, err := client.Webhooks.Profiles.Add(ctx, endpoint.ID, body)
if err != nil {
	log.Fatal(err)
}

fmt.Println(added.Added, "added,", added.AlreadySubscribed, "already subscribed")

for subscription, err := range client.Webhooks.Profiles.ListAll(ctx, endpoint.ID) {
	if err != nil {
		log.Fatal(err)
	}

	fmt.Println(subscription.ProfileID, "since", subscription.CreatedAt)
}

_, err = client.Webhooks.Profiles.Remove(ctx, endpoint.ID, body)
```

`Add` and `Remove` take 1 to 100 ids a call. Passing the application's subscription cap returns an error matching
`statscc.KindSubscriptionLimitReached` and adds none. An endpoint the application does not own returns one matching
`statscc.KindUnknownWebhook`.

An endpoint's id is a `statscc.WebhookID`, `wh_` and a ULID such as `wh_01jcq7w8zk5m3n4p6r8t0v2x4z`. Convert one you
stored with `statscc.WebhookID(id)`. The SDK sends it as given, and anything else returns an error matching
`statscc.ErrValidation` whose issue has kind `statscc.ValidationKindInvalidID`.

## Types

Every schema of the API is a type under its OpenAPI name, such as `FullProfileEntity` and `MatchDetailsEntity`, with Go
field names and the usual initialisms (`ID`, `URL`, `IDs`). They are generated by `go generate` from
[`openapi/siege.json`](../../openapi/siege.json) with [oapi-codegen](https://github.com/oapi-codegen/oapi-codegen).
Timestamps are `time.Time`. Ids are the strings the API sends, never parsed.

A field the API may leave out or send as null is a pointer, or a nil slice or map. The ids the developer platform hands
out are a prefix and a 26-character ULID. `WebhookID` (`wh_`) and `RequestID` (`req_`), which the document names, are
their own string types, so a profile id cannot be passed where an endpoint's belongs. `WebhookEventID` (`evt_`) is too.
Profile and match ids are UUIDs, as `string`s.

Every enum is a string type with a constant per known value, such as `statscc.SearchResultTypeAlias`, and decodes a
value the API adds later as it was sent, so a `switch` keeps a `default` branch and `Valid()` reports whether a value is
a known one. A leaderboard's `Value` is a `float64`, which holds a count and a rate alike. A validation issue's path is
a slice of `PathSegment`, each a key or an index.

The document describes the API's routes, not the requests stats.cc sends, so the webhook event types are written by
hand.

## Development

```sh
go generate                              # write generated.go from openapi/siege.json
go run -C codegen . --check              # the generated types match openapi/siege.json
gofmt -l .
go vet ./...
golangci-lint run
go test -race ./...
```

The generator is its own module in `codegen/`, so oapi-codegen never reaches the SDK's own `go.mod`. After refreshing
`openapi/siege.json`, run `go generate` and commit the document and `generated.go` together. `generated.go` is never
edited by hand: change `codegen/` instead. CI runs these checks on the latest Go and the tests on every Go release from
1.23, the oldest the module supports. The style the code follows is in
[`.agents/rules/go-style.md`](../../.agents/rules/go-style.md), and how it is tested in
[`.agents/rules/testing.md`](../../.agents/rules/testing.md).

## License

MIT
