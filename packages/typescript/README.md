# @stats-cc/sdk

The TypeScript SDK for the [stats.cc](https://stats.cc) Rainbow Six Siege API. It has no dependencies, ships ESM and
CommonJS with types, and runs anywhere `fetch` does: Node 20+, browsers, Cloudflare Workers, Deno and Bun.

## Install

```sh
npm install @stats-cc/sdk
```

## Quickstart

```ts
import { StatsCC } from "@stats-cc/sdk";

const statscc = new StatsCC("scc_...");

const profile = await statscc.profiles.getByUsername("pc", "Nordwind");
console.log(profile.username, profile.level);

const matches = await statscc.profiles.listMatches(profile.id, { playlist: "ranked", limit: 5 });

for (const match of matches) {
	console.log(match.map, match.player_summary.kills);
}
```

`Nordwind` is a placeholder: replace it with a real player's username, or the lookup throws `NotFoundError` with kind
`unknown_profile`.

Parameters and fields keep the API's `snake_case` names, so the [API reference](https://developers.stats.cc) reads the
same as your code. Game concepts such as maps and ranks come back as slugs, which the [config](#config-and-slugs) turns
into display names.

## Configuration

```ts
const statscc = new StatsCC("scc_...", {
	baseURL: "https://api.stats.cc/siege", // defaults to STATSCC_BASE_URL, then this
	timeout: 30_000, // ms per attempt, and a timed-out attempt is retried
	maxRetries: 2, // retries of a 429, a 5xx, a timeout or a connection failure
	maxRetryDelay: 60_000, // the longest Retry-After, in ms, worth waiting out
	headers: { "x-my-header": "value" }, // sent with every request
	fetch: customFetch, // defaults to the global fetch
	configCache: true, // keep a copy of the config, off by default
});
```

The first argument is the API key. Leave it out and the client reads `STATSCC_API_KEY`, or pass `null` for a client that
only verifies webhooks. In a browser, use a publishable key (`scc_pub_...`), never a secret one.

## Resources

One method per operation. Path parameters come first, then the query or body, then
[request options](#per-request-options).

| Method                                                   | Route                                             | Scope                 |
| -------------------------------------------------------- | ------------------------------------------------- | --------------------- |
| `config.get({ locale })`                                 | `GET /v2/config`                                  | any                   |
| `config.objects({ locale })`                             | `GET /v2/config/objects`                          | any                   |
| `profiles.get(id, query?)`                               | `GET /v2/profiles/{profile_id}`                   | `profiles`            |
| `profiles.getByUsername(platform, username, query?)`     | `GET /v2/profiles/{platform_slug}/{username}`     | `profiles`            |
| `profiles.getByVanity(name, query?)`                     | `GET /v2/profiles/vanity/{name}`                  | `profiles`            |
| `profiles.search(query)`                                 | `GET /v2/profiles/search`                         | `profiles`            |
| `profiles.batch({ profile_ids })`                        | `POST /v2/profiles/batch`                         | `profiles`            |
| `profiles.getSummary(id, query?)`                        | `GET /v2/profiles/{profile_id}/summary`           | `profiles`            |
| `profiles.listMatches(id, query?)`                       | `GET /v2/profiles/{profile_id}/matches`           | `profiles`, `matches` |
| `profiles.listEncounters(id, query?)`                    | `GET /v2/profiles/{profile_id}/encounters`        | `profiles`, `matches` |
| `profiles.listMaps(id, query?)`                          | `GET /v2/profiles/{profile_id}/maps`              | `profiles`            |
| `profiles.listOperators(id, query?)`                     | `GET /v2/profiles/{profile_id}/operators`         | `profiles`            |
| `profiles.listDatacenters(id, query?)`                   | `GET /v2/profiles/{profile_id}/datacenters`       | `profiles`            |
| `profiles.listSessions(id, query?)`                      | `GET /v2/profiles/{profile_id}/sessions`          | `profiles`            |
| `profiles.getWrapped(id)`                                | `GET /v2/profiles/{profile_id}/wrapped`           | `profiles`            |
| `profiles.listWrappedPlatforms(id)`                      | `GET /v2/profiles/{profile_id}/wrapped/platforms` | `profiles`            |
| `profiles.requestUpdate(id)`                             | `POST /v2/profiles/{profile_id}/update`           | `profiles:update`     |
| `matches.get(id)`                                        | `GET /v2/matches/{match_id}`                      | `matches`             |
| `matches.batch({ match_ids })`                           | `POST /v2/matches/batch`                          | `matches`             |
| `matches.listRecent()`                                   | `GET /v2/matches/recent`                          | `matches`             |
| `leaderboards.getRanked(query)`                          | `GET /v2/leaderboards/ranked`                     | `leaderboards`        |
| `leaderboards.getLevel(query)`                           | `GET /v2/leaderboards/level`                      | `leaderboards`        |
| `leaderboards.getMode(mode, query)`                      | `GET /v2/leaderboards/modes/{mode}`               | `leaderboards`        |
| `leaderboards.getPlaylist(playlist, query)`              | `GET /v2/leaderboards/playlists/{playlist}`       | `leaderboards`        |
| `distributions.getRanks(query?)`                         | `GET /v2/distributions/ranks`                     | `leaderboards`        |
| `distributions.getWrapped()`                             | `GET /v2/distributions/wrapped`                   | `leaderboards`        |
| `bans.getTimeline(query)`                                | `GET /v2/bans/timeline`                           | `bans`                |
| `items.search(query?)`                                   | `GET /v2/items`                                   | `items`               |
| `items.get(id)`                                          | `GET /v2/items/{item_id}`                         | `items`               |
| `stats.get()`                                            | `GET /v2/stats`                                   | `matches`             |
| `webhooks.list()`                                        | `GET /v2/webhooks`                                | `webhooks`            |
| `webhooks.profiles.list(webhookId, { cursor })`          | `GET /v2/webhooks/{webhook_id}/profiles`          | `webhooks`            |
| `webhooks.profiles.add(webhookId, { profile_ids })`      | `PUT /v2/webhooks/{webhook_id}/profiles`          | `webhooks`            |
| `webhooks.profiles.remove(webhookId, { profile_ids })`   | `DELETE /v2/webhooks/{webhook_id}/profiles`       | `webhooks`            |
| `webhooks.verify({ payload, headers, secret })`          | none, verifies a request you received             |                       |
| `webhooks.verifySignature({ payload, headers, secret })` | none, verifies a request without parsing it       |                       |

- Send a key on every request. For now the API still answers a request without one, limited per address and with none of
  an application's limits, but it will answer 401 (`AuthenticationError`) once keys are required
- An unknown, revoked or expired key throws `AuthenticationError`, and a missing scope `MissingScopeError`
- Config and webhook subscriptions never count against the quota, and `config.get` is not rate limited
- An array parameter is sent once per item: `{ tags: ["Y8S3,Y8S4", "rarity_legendary"] }` asks for legendary items from
  either season

## Config and slugs

`GET /v2/config` lists every season, rank, map, operator and other game concept by its slug. Turn on `configCache` and
the client keeps a copy, so you can look slugs up without a request each time:

```ts
const statscc = new StatsCC("scc_...", { configCache: true });

const config = await statscc.config.cached();
const profile = await statscc.profiles.get(id);
const record = profile.ranked_season_records[config.data.constants.slugs.current_season];
const rank = record && config.rank(record.rank);
console.log(rank?.display);
```

Each kind of slug has its own type, such as `SeasonSlug`, `RankSlug` and `MapSlug`. A lookup takes only its own kind, so
`config.map(profile.platform)` is a type error. Request parameters also take a plain string, as in
`{ season: "y11s4" }`. To look up a slug you hold as a string, wrap it: `config.rank(RankSlug("v7-gold-ii"))`.

`cached()` fetches the config the first time, then returns the same copy until it is older than `refreshInterval`, an
hour by default. If a later fetch fails, it keeps the old copy, calls `onRefreshError`, and serves the old copy for a
minute before it fetches again. To keep the copy fresh on a timer instead, start a background refresh:

```ts
const statscc = new StatsCC("scc_...", {
	configCache: {
		refreshInterval: 15 * 60_000, // ms a copy stays current
		locale: "fr", // display strings in French
		onRefreshError: (error) => console.warn("config refresh failed:", error.message),
	},
});

const refresh = statscc.config.startBackgroundRefresh();
const gold = (await statscc.config.cached()).rank(RankSlug("v7-gold-ii"));
console.log(gold?.display);
refresh.stop();
```

The timer never keeps a process alive, and `using refresh = ...` stops it at the end of the block. `config.refresh()`
fetches a new copy now. `config.get()` always fetches and never touches the cache. With the cache off, `cached()`,
`refresh()` and `startBackgroundRefresh()` throw a `StatsCCError`. `SiegeConfig.from(entity)` wraps a config you fetched
yourself, and `ALL_PLATFORM_FAMILIES` is the `platform` a leaderboard takes for every platform at once.

## Per-request options

Every method takes request options last, overriding the client's for that call:

```ts
const controller = new AbortController();

const profile = await statscc.profiles.get(id, undefined, {
	timeout: 5_000,
	maxRetries: 0,
	signal: controller.signal,
	headers: { "x-app-version": appVersion },
});
```

## Errors

Everything the SDK throws is a `StatsCCError`. A response outside 2xx is an `APIError` with the API's `status`, `kind`,
`message` and `requestId` (quote it to support), plus the headers, body, and rate-limit and quota state.

```ts
import { APIError, MissingScopeError, NotFoundError, QuotaExceededError, RateLimitError } from "@stats-cc/sdk";

try {
	await statscc.profiles.get(id);
} catch (error) {
	if (error instanceof NotFoundError) {
		// kind is unknown_profile, also for a hidden profile
	} else if (error instanceof QuotaExceededError) {
		console.log("quota resets in", error.retryAfter, "seconds");
	} else if (error instanceof RateLimitError) {
		console.log("retry in", error.retryAfter, "seconds");
	} else if (error instanceof MissingScopeError) {
		// ask for the scope in the developer dashboard
	} else if (error instanceof APIError) {
		console.error(error.status, error.kind, error.message, error.requestId);
	} else {
		throw error;
	}
}
```

| Class                      | When                                                                        |
| -------------------------- | --------------------------------------------------------------------------- |
| `BadRequestError`          | 400                                                                         |
| `ValidationError`          | 400 `validation_failure`, with `issues` naming each rejected parameter      |
| `AuthenticationError`      | 401                                                                         |
| `PermissionDeniedError`    | 403, such as `application_revoked`, `ip_not_allowed`, `profile_not_allowed` |
| `MissingScopeError`        | 403 `missing_scope`                                                         |
| `NotFoundError`            | 404, such as `unknown_profile` or `unknown_webhook`                         |
| `ConflictError`            | 409, such as `profile_update_too_soon` or `subscription_limit_reached`      |
| `RateLimitError`           | 429 `rate_limited`, with `retryAfter`, once retries run out                 |
| `QuotaExceededError`       | 429 `quota_exceeded`, with `retryAfter` until the window resets             |
| `InternalServerError`      | 5xx, such as `503 timeout`, once retries run out                            |
| `APIError`                 | any other status                                                            |
| `APIConnectionError`       | no response, such as a DNS failure                                          |
| `APITimeoutError`          | the call ran past its `timeout`                                             |
| `APIUserAbortError`        | the caller's `signal` aborted                                               |
| `WebhookVerificationError` | a webhook request failed verification                                       |

`403 profile_not_allowed` means the application may read only certain profiles and the request reached another. A
sandbox application is always limited this way, to its test profiles (at most 5, added in the developer dashboard).
While limited, `profiles.search` finds only those profiles and `matches.listRecent` is refused.

## Retries

The client retries a `429 rate_limited`, a 5xx, a timeout or a connection failure up to `maxRetries` times. It waits as
long as `Retry-After` asks, or backs off from 0.5 s to 8 s with jitter. A `Retry-After` longer than `maxRetryDelay`
throws at once.

`429 quota_exceeded` is never retried, since the quota lasts until its window resets. A 5xx or a 429 is not charged
against the quota, so a retry costs only when it succeeds.

## Rate limits and quota

Responses carry the application's rate bucket and the quota window closest to running out. Read them from the latest
response, or from one call:

```ts
await statscc.profiles.get(id);
const quota = statscc.lastResponse?.quota;
const rateLimit = statscc.lastResponse?.rateLimit;
console.log(`${quota?.remaining} of ${quota?.limit} left until ${quota?.resetAt.toISOString()}`);
console.log(`${rateLimit?.remaining} requests left in the bucket, full in ${rateLimit?.reset} s`);

const { data: profile, response } = await statscc.profiles.get(id).withResponse();
console.log(response.quota?.remaining);
```

With several calls in flight, prefer `withResponse()`: `lastResponse` is whichever response arrived last.

## Pagination

Awaiting a list method gives one page. `for await` walks every item, fetching pages as it goes. `toArray({ maxItems })`
collects items, and `pages()` walks whole pages.

```ts
// `for await` fetches the next page whenever one runs out, and each page is a request, so stop early
for await (const entry of statscc.leaderboards.getRanked({ stat: "rp", platform: "pc" })) {
	console.log(entry.position, entry.profile.username);
	if (entry.position >= 250) break;
}

const items = await statscc.items.search({ name: "black ice" }).toArray({ maxItems: 250 });

for await (const page of statscc.items.search({ name: "black ice", per_page: 100 }).pages()) {
	console.log(page.pagination.page, "of", page.pagination.total_pages);
}

// Match history pages backwards through `before`, stopping at a short page
const recent = await statscc.profiles.listMatches(profileId, { playlist: "ranked" }).toArray({ maxItems: 100 });
```

Each page is a request and, outside the webhook routes, counts against the quota, so cap long walks with `maxItems`.

## Webhooks

### Verifying requests

stats.cc signs webhook requests with [Standard Webhooks](https://www.standardwebhooks.com). `verifyWebhook` checks the
signature and the timestamp, then returns the typed event. Pass the raw body: a parsed and re-serialized one will not
verify.

```ts
import { verifyWebhook, WebhookVerificationError } from "@stats-cc/sdk";

// Cloudflare Workers, Next.js route handlers, Deno, Bun: anything with a Request
export default {
	async fetch(request: Request, env: { STATSCC_WEBHOOK_SECRET: string }) {
		try {
			const event = await verifyWebhook({
				payload: await request.text(),
				headers: request.headers,
				secret: env.STATSCC_WEBHOOK_SECRET,
			});

			switch (event.type) {
				case "match.ended":
					console.log(event.data.match_id, event.data.profiles);
					break;
				case "profile.updated":
					console.log(event.data.username, event.data.ranks);
					break;
				default:
					// an event type this version does not know yet, returned as received
					break;
			}

			return new Response(null, { status: 204 });
		} catch (error) {
			if (error instanceof WebhookVerificationError) return new Response(null, { status: 400 });
			throw error;
		}
	},
};
```

```ts
// Express: keep the body raw on this route, and keep the endpoint's secret in your config
app.post("/webhooks/statscc", express.raw({ type: "application/json" }), async (req, res) => {
	const event = await verifyWebhook({ payload: req.body, headers: req.headers, secret: config.webhookSecret });
	res.sendStatus(204);
	await handle(event);
});
```

- A request more than 5 minutes old or ahead is refused. Set `tolerance`, in seconds, to change that
- `now` is the time the timestamp is checked against, in milliseconds since the Unix epoch as `Date.now()` returns it,
  which it defaults to. Set it in a test
- A malformed secret, such as a `whsec_...` placeholder, or an empty list of secrets throws a plain `StatsCCError`
  rather than `WebhookVerificationError`, so the handler above lets it through as a server error instead of a 400 that
  blames the request. A secret is base64, with or without its `whsec_` prefix
- Answer with a 2xx quickly and do slow work after. A request that fails or takes over 10 s is retried with the same
  `event.id` (`evt_...`), so use it to skip duplicates
- `statscc.webhooks.verify(...)` does the same from a client

To check a request without parsing its body, such as to forward it unchanged, `verifyWebhookSignature` runs the same
checks and returns the raw body as bytes:

```ts
const body: Uint8Array = await verifyWebhookSignature({ payload, headers, secret: env.STATSCC_WEBHOOK_SECRET });
```

When you roll a secret, the old one keeps signing for the grace period you chose, and each request carries a signature
from both. Pass both secrets to switch over without a gap:

```ts
await verifyWebhook({ payload, headers, secret: [env.STATSCC_WEBHOOK_SECRET_NEW, env.STATSCC_WEBHOOK_SECRET_OLD] });
```

### Subscribing profiles

An endpoint receives events for the profiles subscribed to it. Subscribing needs a secret key with the `webhooks` scope:

```ts
const [endpoint] = await statscc.webhooks.list();
if (endpoint === undefined) throw new Error("Add a webhook endpoint in the developer dashboard first");

const { added, already_subscribed } = await statscc.webhooks.profiles.add(endpoint.id, { profile_ids: [profileId] });

for await (const subscription of statscc.webhooks.profiles.list(endpoint.id)) {
	console.log(subscription.profile_id, subscription.created_at);
}

await statscc.webhooks.profiles.remove(endpoint.id, { profile_ids: [profileId] });
```

- `add` and `remove` take 1 to 100 ids a call
- Going past the application's subscription cap throws `ConflictError` (`subscription_limit_reached`) and adds none
- An endpoint id is `wh_...`. One the application does not own throws `NotFoundError` (`unknown_webhook`), and a
  malformed one `ValidationError`, whose `kind` is `validation_failure` and whose `issues[0].kind` is `invalid_id`

## Types

Every schema of the API is exported under its OpenAPI name, with helpers that read an operation's types:

```ts
import type { FullProfileEntity, MatchDetailsEntity, QueryOf, ResponseOf } from "@stats-cc/sdk";

type MatchesQuery = QueryOf<"get_profile_matches">;
type Leaderboard = ResponseOf<"get_ranked_leaderboard">;
```

- `paths`, `components` and `operations` are exported too, for tools such as `openapi-fetch`
- Ids are strings: `RequestId` (`req_`), `WebhookId` (`wh_`) and `WebhookEventId` (`evt_`). Profile and match ids are
  UUIDs
- Slugs have their own types, as [above](#config-and-slugs)
- A field with a listed set of values, such as an encounter's `type`, is a union. The API may add a value later, so keep
  a `default` branch in a `switch` over it

## Development

From the repo root, with [moon](https://moonrepo.dev):

```sh
bun moon run typescript:setup      # install dependencies
bun moon run typescript:generate   # regenerate src/generated/ from openapi/siege.json and openapi/slugs.json
bun moon run typescript:fix        # repair the trailing periods and blank lines the style check reports
bun moon run typescript:check      # everything CI runs
```

The style rules are in [`.agents/rules/typescript-style.md`](../../.agents/rules/typescript-style.md). Tests answer with
bodies from the OpenAPI document or captured responses in `test/fixtures/`, and every TypeScript sample in this README
runs as a module in `test/readme/`.

## License

MIT
