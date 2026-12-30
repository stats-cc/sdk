# statscc

The Go SDK for the [stats.cc](https://stats.cc) Rainbow Six Siege API. One client with a method per operation, typed
errors, retries, pagination as iterators, a config cache with typed slugs, and webhook verification. It needs Go 1.23 or
later and nothing outside the standard library.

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

`Nordwind` is a placeholder: replace it with a real player's username, or the lookup fails with an error that matches
`statscc.ErrNotFound` and `statscc.KindUnknownProfile`.

Field names are the API's in Go form, such as `PlayerSummary` for `player_summary`, so the
[API reference](https://developers.stats.cc) matches your code.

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

- The key is a secret key or a publishable one (`scc_pub_...`). Send one on every request. For now the API still answers
  a request without a key, limited per address and with none of an application's limits, but it will answer 401
  (`statscc.ErrAuthentication`) once keys are required. Webhook verification needs no key, and `statscc.WithoutAPIKey()`
  sends none even when `STATSCC_API_KEY` is set
- A `*Client` is safe for concurrent use: create one and share it
- Options are checked when a request is made, so an invalid base URL or header returns a `*statscc.ConfigError` from
  each call

## Resources

One method per operation, grouped by resource. Each takes a `context.Context`, then the path parameters, then a
generated `<Operation>Params` struct for the query: by value when some fields are required, otherwise a pointer, `nil`
for none. Optional fields are pointers, which `statscc.Ptr` fills, except slugs, which are left out when empty.

| Resource        | Methods                                                                                                                                                                                                                        | Scope                         |
| --------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------- |
| `Config`        | `Get`, `Objects`, and `Cached`, `Refresh`, `StartBackgroundRefresh` for the [cache](#config-and-slugs)                                                                                                                         | any                           |
| `Profiles`      | `Get`, `GetByUsername`, `GetByVanity`, `Search`, `Batch`, `GetSummary`, `ListMatches`, `ListEncounters`, `ListMaps`, `ListOperators`, `ListDatacenters`, `ListSessions`, `GetWrapped`, `ListWrappedPlatforms`, `RequestUpdate` | `profiles`                    |
| `Matches`       | `Get`, `Batch`, `ListRecent`                                                                                                                                                                                                   | `matches`                     |
| `Leaderboards`  | `GetRanked`, `GetLevel`, `GetMode`, `GetPlaylist`                                                                                                                                                                              | `leaderboards`                |
| `Distributions` | `GetRanks`, `GetWrapped`                                                                                                                                                                                                       | `leaderboards`                |
| `Bans`          | `GetTimeline`                                                                                                                                                                                                                  | `bans`                        |
| `Items`         | `Search`, `Get`                                                                                                                                                                                                                | `items`                       |
| `Stats`         | `Get`                                                                                                                                                                                                                          | `matches`                     |
| `Webhooks`      | `List`, `Verify`, and `Profiles.List`, `Profiles.Add`, `Profiles.Remove`                                                                                                                                                       | `webhooks`, with a secret key |

- `ListMatches` and `ListEncounters` also need the `matches` scope, and `RequestUpdate` needs `profiles:update`
- A slice query field is sent once per item: `Tags: []string{"Y8S3,Y8S4", "rarity_legendary"}` asks for legendary items
  from either season
- Config never counts against the quota, and `Config.Get` is not rate limited. A batch counts once, whatever the number
  of ids. Webhook subscriptions never count

## Config and slugs

Game concepts such as seasons, ranks, maps and playlists come back as slugs, keys into the collections of
`GET /v2/config`. Each kind of slug is its own type, such as `statscc.RankSlug` and `statscc.MapSlug`, and the config
looks each up by its own kind. A `MapSlug` passed where a `RankSlug` belongs does not compile. A parameter also takes a
plain string literal, such as `Playlist: "ranked"` above.

Turn on the cache when building the client. `Cached` fetches the config once and refetches it when it grows older than
`RefreshInterval`, one hour by default. Background refresh keeps it current from a goroutine until you stop it or its
context ends:

```go
func printRank(ctx context.Context, profileID string) error {
	client := statscc.NewClient("scc_...", statscc.WithConfigCache(statscc.ConfigCacheOptions{
		RefreshInterval: 15 * time.Minute,
	}))

	stop, err := client.Config.StartBackgroundRefresh(ctx)
	if err != nil {
		return err
	}

	defer stop()

	config, err := client.Config.Cached(ctx)
	if err != nil {
		return err
	}

	profile, err := client.Profiles.Get(ctx, profileID, nil)
	if err != nil {
		return err
	}

	season := config.Data.Constants.Slugs.CurrentSeason
	if record, ok := profile.RankedSeasonRecords[season]; ok {
		rank, _ := config.Rank(record.Rank)
		fmt.Println(profile.Username, "is", rank.Display, "this season")
	}

	return nil
}
```

- Callers that ask while a fetch is in flight share it. When a refetch fails, `Cached` keeps returning the old copy,
  passes the error to `OnRefreshError`, and fetches again only once a minute has passed
- `Refresh` fetches now, whatever the copy's age. `Config.Get` always fetches and never touches the cache
- `ConfigCacheOptions` also takes a `Locale` and a `Now` clock. `statscc.NewSiegeConfig(entity)` wraps a config you
  fetched yourself
- `statscc.AllPlatformFamilies` is the `platform` value for every platform at once

## Per-request options

Every method takes the client's options after its arguments, for that call only. The context cancels the call and any
retry still to come.

```go
ctx, cancel := context.WithTimeout(ctx, 20*time.Second)
defer cancel()

profile, err := client.Profiles.Get(ctx, profileID, &statscc.GetProfileParams{IncrementViews: statscc.Ptr(false)},
	statscc.WithTimeout(5*time.Second),
	statscc.WithMaxRetries(0),
	statscc.WithHeader("x-app-version", appVersion),
)
```

A canceled call returns the context's own error, so `errors.Is(err, context.Canceled)` tells it apart.

## Errors

A response outside 2xx is a `*statscc.APIError` with `Status`, `Kind`, `Message`, `RequestID`, the headers, the body and
the rate-limit and quota state. Match its class with a sentinel, its kind with an `ErrorKind`, and read it with
`errors.As`:

```go
profile, err := client.Profiles.Get(ctx, profileID, nil)

var apiErr *statscc.APIError

switch {
case err == nil:
	fmt.Println(profile.Username)
case errors.Is(err, statscc.KindUnknownProfile):
	fmt.Println("no profile at this id, or a hidden one")
case errors.Is(err, statscc.ErrQuotaExceeded) && errors.As(err, &apiErr):
	fmt.Println("quota resets in", apiErr.RetryAfter)
case errors.As(err, &apiErr):
	log.Println(apiErr.Status, apiErr.Kind, apiErr.Message, apiErr.RequestID)
default:
	log.Println(err)
}
```

| Sentinel              | When                                                                     |
| --------------------- | ------------------------------------------------------------------------ |
| `ErrBadRequest`       | 400                                                                      |
| `ErrValidation`       | 400 `validation_failure`, with `Issues`. Also matches `ErrBadRequest`    |
| `ErrAuthentication`   | 401                                                                      |
| `ErrPermissionDenied` | 403, such as `ip_not_allowed` or `profile_not_allowed`                   |
| `ErrMissingScope`     | 403 `missing_scope`. Also matches `ErrPermissionDenied`                  |
| `ErrNotFound`         | 404, such as `unknown_profile`                                           |
| `ErrConflict`         | 409, such as `profile_update_too_soon`                                   |
| `ErrRateLimit`        | 429 `rate_limited`, once retries run out                                 |
| `ErrQuotaExceeded`    | 429 `quota_exceeded`, with `RetryAfter` until the quota resets           |
| `ErrInternalServer`   | 5xx, once retries run out                                                |
| `ErrConnection`       | no response: a `*ConnectionError` or a `*TimeoutError`                   |
| `ErrTimeout`          | an attempt ran past its timeout, once retries run out: a `*TimeoutError` |

- Any other status is an `*APIError` that matches its kind and no sentinel. The API may add kinds, so handle an unknown
  one by its status
- A 2xx body that is not the documented JSON is a `*DecodeError`, and a bad option a `*ConfigError`
- `403 profile_not_allowed` means the application is restricted to certain profiles and the request reached another. A
  sandbox application always is, to its test profiles (at most 5, added in the developer dashboard). Search then finds
  only those profiles, and recent matches are refused
- Quote the request id, such as `req_01jcq7w8zk5m3n4p6r8t0v2x4z`, when you contact support

## Retries

A `429 rate_limited`, a 5xx, a timeout or a connection failure is retried, twice by default. The client waits as long as
`Retry-After` asks, or otherwise backs off from 0.5 s to 8 s with jitter. A `Retry-After` longer than
`WithMaxRetryDelay` returns the error at once. `429 quota_exceeded` is never retried.

A 5xx or a 429 is not charged against the quota, so a retry costs only when it succeeds.

## Rate limits and quota

A response to a key carries the rate bucket and the quota window closest to running out. Read them from the latest
response, or from one call with `statscc.WithResponse`, which is the one to use with calls in flight at once:

```go
if _, err := client.Profiles.Get(ctx, profileID, nil); err != nil {
	log.Fatal(err)
}

if last := client.LastResponse(); last != nil && last.Quota != nil {
	fmt.Println(last.Quota.Remaining, "of", last.Quota.Limit, "left until", last.Quota.ResetAt)
}

var meta statscc.ResponseMeta

profile, err := client.Profiles.Get(ctx, profileID, nil, statscc.WithResponse(&meta))
```

## Pagination

A list method returns one page. Its `All` form is an iterator over every item, and its `Pager` form walks whole pages.
`statscc.Collect` gathers items up to a cap. Each page is a request, so cap long walks.

```go
params := statscc.GetRankedLeaderboardParams{Stat: "rp", Platform: "pc"}

// The iterator fetches the next page whenever one runs out, and each page is a request, so stop early
for entry, err := range client.Leaderboards.GetRankedAll(ctx, params) {
	if err != nil {
		log.Fatal(err)
	}

	fmt.Println(entry.Position, entry.Profile.Username)

	if entry.Position >= 250 {
		break
	}
}

pager := client.Items.SearchPager(&statscc.SearchItemsParams{Name: statscc.Ptr("black ice")})

for pager.More() {
	page, err := pager.NextPage(ctx)
	if err != nil {
		log.Fatal(err)
	}

	fmt.Println(len(page.Items))
}

recent, err := statscc.Collect(client.Profiles.ListMatchesAll(ctx, profileID, nil), 100)
```

`All` and `Pager` forms exist for every leaderboard, `Items.Search`, `Profiles.ListMatches` and
`Webhooks.Profiles.List`. An iterator stops at the first error, which it yields.

## Webhooks

### Verifying requests

stats.cc signs webhook requests by the [Standard Webhooks](https://www.standardwebhooks.com) specification. A
`statscc.Webhook` checks each request against your endpoint's secret and returns the typed event. Its `Handler` answers
204 when your function returns nil, 400 to a request that fails verification, and 500 when your function fails, so
stats.cc retries the event:

```go
webhook, err := statscc.NewWebhook(os.Getenv("STATSCC_WEBHOOK_SECRET"))
if err != nil {
	log.Fatal(err)
}

http.Handle("POST /webhooks/statscc", webhook.Handler(func(ctx context.Context, event *statscc.WebhookEvent) error {
	switch data := event.Data.(type) {
	case *statscc.MatchEndedData:
		fmt.Println(data.MatchID, data.Map, data.Scores)
	case *statscc.ProfileUpdatedData:
		fmt.Println(data.Username, data.Ranks)
	default:
		// an event type this version does not know yet, as *statscc.UnknownEventData
	}

	return nil
}))
```

- To verify by hand, pass the raw body to `webhook.Verify(payload, r.Header)`. A body parsed and encoded again will not
  verify. `client.Webhooks.Verify(payload, header, secrets...)` does the same in one call
- A request more than 5 minutes old or early is refused. `webhook.WithTolerance(d)` changes that, and
  `webhook.VerifyAt(payload, header, now)` checks against `now`, a `time.Time`, in place of the system clock, for a test
- `NewWebhook` returns a `*statscc.ConfigError` for a malformed secret or for none. A secret is base64, with or without
  its `whsec_` prefix
- A failure is a `*statscc.WebhookVerificationError` whose `Reason`, such as `statscc.ErrWebhookNoMatchingSignature`,
  says why
- Answer quickly: a request that fails or takes longer than 10 s is retried with the same `event.ID`, so skip duplicates
  by it
- While rolling a secret, pass both, and a request signed with either verifies:

```go
webhook, err := statscc.NewWebhook(newSecret, oldSecret)
```

### Subscribing profiles

An endpoint receives events for the profiles subscribed to it:

```go
endpoints, err := client.Webhooks.List(ctx)
if err != nil {
	log.Fatal(err)
}

body := statscc.WebhookProfilesBody{ProfileIDs: []string{profileID}}

added, err := client.Webhooks.Profiles.Add(ctx, endpoints[0].ID, body)
if err != nil {
	log.Fatal(err)
}

fmt.Println(added.Added, "added,", added.AlreadySubscribed, "already subscribed")

for subscription, err := range client.Webhooks.Profiles.ListAll(ctx, endpoints[0].ID) {
	if err != nil {
		log.Fatal(err)
	}

	fmt.Println(subscription.ProfileID, "since", subscription.CreatedAt)
}
```

`Add` and `Remove` take 1 to 100 ids a call. Going past the application's subscription cap returns an error matching
`statscc.KindSubscriptionLimitReached`. An endpoint id is a `statscc.WebhookID`: convert a stored one with
`statscc.WebhookID(id)`.

## Types

- Every schema is a type under its OpenAPI name, such as `FullProfileEntity`, generated from
  [`openapi/siege.json`](../../openapi/siege.json)
- A field the API may leave out or send as null is a pointer, or a nil slice or map. Timestamps are `time.Time`
- Profile and match ids are `string`s. `WebhookID`, `RequestID` and `WebhookEventID` are their own string types, so one
  kind of id cannot be passed for another
- An enum is a string type with a constant per known value. A value the API adds later decodes as sent, so keep a
  `default` branch, and `Valid()` reports whether a value is known
- The webhook event types are written by hand, since the document describes the API's routes, not the requests stats.cc
  sends

## Development

Run each step through moon from the repo root, as CI does:

```sh
bun moon run go:generate      # write generated.go and generated_slugs.go
bun moon run go:fix           # format, sort imports and add the blank lines the style asks for
bun moon run go:check         # every check CI runs on the newest Go
```

`go:check` runs `go:generate-check`, `go:fmt-check`, `go:blank-lines-check`, `go:vet`, `go:vet-codegen`, `go:lint`,
`go:test-codegen` and `go:test-race`. CI also runs `go:vet` and `go:test` on every Go release from 1.23. `-race` needs
cgo, so on Windows run `go:test` instead, or the race tests in a container:
`docker run --rm -v "$PWD:/src" -w /src/packages/go golang:1.27 go test -race ./...`.

- The public API is the one package at the module root. `internal/` holds what you never import: retries, the HTTP
  transport and the webhook signature check
- `codegen/` is a separate module, so its dependencies never reach yours. It holds the generator, which reads
  `openapi/siege.json` and `openapi/slugs.json`, and the blank-line check
- Generated files are never edited by hand: change `codegen/` and regenerate
- The code style is in [`go-style.md`](../../.agents/rules/go-style.md), and the testing rules in
  [`testing.md`](../../.agents/rules/testing.md)

## License

MIT
