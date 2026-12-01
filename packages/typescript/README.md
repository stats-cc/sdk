# @stats-cc/sdk

The TypeScript SDK for the [stats.cc](https://stats.cc) Rainbow Six Siege API. It runs on Node 20+, browsers, Cloudflare
Workers, Deno, Bun and any runtime with `fetch`, ships ESM and CommonJS builds with types, and has no dependencies.

Its types are generated from the API's OpenAPI document, so every parameter and response field matches the API.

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

Parameters and response fields use the API's own `snake_case` names, so the [API reference](https://developers.stats.cc)
reads the same as your code. Game concepts come back as slugs, which `statscc.config.get()` resolves to display names.

## Configuration

```ts
const statscc = new StatsCC("scc_...", {
	baseURL: "https://api.stats.cc/siege", // defaults to STATSCC_BASE_URL, then this
	timeout: 30_000, // ms per attempt, and a timed-out attempt is retried
	maxRetries: 2, // retries of a 429, a 5xx, a timeout or a connection failure
	maxRetryDelay: 60_000, // the longest Retry-After, in ms, worth waiting out
	headers: { "x-my-header": "value" }, // sent with every request
	fetch: customFetch, // defaults to the global fetch
});
```

The API key is the first argument, a secret key or a publishable one (`scc_pub_...`), and every other option goes in the
object after it. Leave the key out and the client reads `STATSCC_API_KEY`, so `new StatsCC()` and
`new StatsCC(undefined, { timeout: 10_000 })` both take it from the environment.

Every route needs an API key. Webhook verification needs none, so pass `null` as the key for a client used only to
verify webhooks, and it sends none even when `STATSCC_API_KEY` is set.

## Resources

Every public operation is one method, grouped by resource. Path parameters are positional, then the query or body, then
[request options](#per-request-options).

| Method                                                   | Route                                         | Scope                 |
| -------------------------------------------------------- | --------------------------------------------- | --------------------- |
| `config.get({ locale })`                                 | `GET /v2/config`                              | any                   |
| `config.objects({ locale })`                             | `GET /v2/config/objects`                      | any                   |
| `profiles.get(id, query?)`                               | `GET /v2/profiles/{profile_id}`               | `profiles`            |
| `profiles.getByUsername(platform, username, query?)`     | `GET /v2/profiles/{platform_slug}/{username}` | `profiles`            |
| `profiles.getByVanity(name, query?)`                     | `GET /v2/profiles/vanity/{name}`              | `profiles`            |
| `profiles.search(query)`                                 | `GET /v2/profiles/search`                     | `profiles`            |
| `profiles.batch({ profile_ids })`                        | `POST /v2/profiles/batch`                     | `profiles`            |
| `profiles.getSummary(id, query?)`                        | `GET /v2/profiles/{profile_id}/summary`       | `profiles`            |
| `profiles.listMatches(id, query?)`                       | `GET /v2/profiles/{profile_id}/matches`       | `profiles`, `matches` |
| `profiles.listEncounters(id, query?)`                    | `GET /v2/profiles/{profile_id}/encounters`    | `profiles`, `matches` |
| `profiles.listMaps(id, query?)`                          | `GET /v2/profiles/{profile_id}/maps`          | `profiles`            |
| `profiles.listOperators(id, query?)`                     | `GET /v2/profiles/{profile_id}/operators`     | `profiles`            |
| `profiles.listDatacenters(id, query?)`                   | `GET /v2/profiles/{profile_id}/datacenters`   | `profiles`            |
| `profiles.listSessions(id)`                              | `GET /v2/profiles/{profile_id}/sessions`      | `profiles`            |
| `profiles.requestUpdate(id)`                             | `POST /v2/profiles/{profile_id}/update`       | `profiles:update`     |
| `matches.get(id)`                                        | `GET /v2/matches/{match_id}`                  | `matches`             |
| `matches.batch({ match_ids })`                           | `POST /v2/matches/batch`                      | `matches`             |
| `matches.listRecent()`                                   | `GET /v2/matches/recent`                      | `matches`             |
| `leaderboards.getRanked(query)`                          | `GET /v2/leaderboards/ranked`                 | `leaderboards`        |
| `leaderboards.getStandard(query)`                        | `GET /v2/leaderboards/standard`               | `leaderboards`        |
| `leaderboards.getLevel(query)`                           | `GET /v2/leaderboards/level`                  | `leaderboards`        |
| `leaderboards.getMode(mode, query)`                      | `GET /v2/leaderboards/modes/{mode}`           | `leaderboards`        |
| `leaderboards.getPlaylist(playlist, query)`              | `GET /v2/leaderboards/playlists/{playlist}`   | `leaderboards`        |
| `distributions.getRanks(query?)`                         | `GET /v2/distributions/ranks`                 | `leaderboards`        |
| `bans.getTimeline(query)`                                | `GET /v2/bans/timeline`                       | `bans`                |
| `items.search(query?)`                                   | `GET /v2/items`                               | `items`               |
| `items.get(id)`                                          | `GET /v2/items/{item_id}`                     | `items`               |
| `webhooks.list()`                                        | `GET /v2/webhooks`                            | `webhooks`            |
| `webhooks.profiles.list(webhookId, { cursor })`          | `GET /v2/webhooks/{webhook_id}/profiles`      | `webhooks`            |
| `webhooks.profiles.add(webhookId, { profile_ids })`      | `PUT /v2/webhooks/{webhook_id}/profiles`      | `webhooks`            |
| `webhooks.profiles.remove(webhookId, { profile_ids })`   | `DELETE /v2/webhooks/{webhook_id}/profiles`   | `webhooks`            |
| `webhooks.verify({ payload, headers, secret })`          | none, verifies a request you received         |                       |
| `webhooks.verifySignature({ payload, headers, secret })` | none, verifies a request without parsing it   |                       |

An array parameter, such as `tags`, is sent once per item, so `{ tags: ["Y8S3,Y8S4", "rarity_legendary"] }` asks for
legendary items from either season.

A request without a key throws an `AuthenticationError`, and a key without the listed scope a `MissingScopeError`.
Config takes a key with any scopes and never counts against the quota, and `config.get` is not rate limited. Webhook
subscriptions need a secret key and never count against the quota.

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

A failed call throws a subclass of `StatsCCError`. A response outside 2xx throws an `APIError` carrying the API's
`kind`, `message`, `requestId` and `status`, plus its headers, body, and the rate-limit and quota state it disclosed.

```ts
import { APIError, MissingScopeError, NotFoundError, QuotaExceededError, RateLimitError } from "@stats-cc/sdk";

try {
	await statscc.profiles.get(id);
} catch (error) {
	if (error instanceof NotFoundError) {
		// kind is unknown_profile or hidden_profile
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

A `403 profile_not_allowed` means the application is restricted to certain profiles and the request reached another. A
sandbox application always is: it reads only its test profiles, at most 5, added in the developer dashboard. Under any
such restriction `profiles.search` finds only the listed profiles, and `matches.listRecent` is refused.

Quote `requestId` when you contact support. It is `req_` and a ULID, such as `req_01jcq7w8zk5m3n4p6r8t0v2x4z`, the same
value the response's `x-request-id` header carries.

## Retries

A `429 rate_limited`, a 5xx, a timeout or a connection failure is retried up to `maxRetries` times (2 by default). The
client waits as long as `Retry-After` asks, or backs off from 0.5 s to 8 s with jitter when it is absent. A
`Retry-After` longer than `maxRetryDelay` throws at once instead of waiting.

`429 quota_exceeded` is never retried: the quota lasts until its window resets, `error.retryAfter` seconds from now.

The API answers `503 timeout` to a request it could not finish in 10 seconds, well inside the client's `timeout`, and
the client retries it like any 5xx. A request answered with a 5xx or a 429 is not charged against the quota, so a retry
costs only when it succeeds.

## Rate limits and quota

Responses to a key carry the application's rate bucket and its quota window closest to running out. Read them from the
latest response, or from one call:

```ts
await statscc.profiles.get(id);
const quota = statscc.lastResponse?.quota;
const rateLimit = statscc.lastResponse?.rateLimit;
console.log(`${quota?.remaining} of ${quota?.limit} left until ${quota?.resetAt.toISOString()}`);
console.log(`${rateLimit?.remaining} requests left in the bucket, full in ${rateLimit?.reset} s`);

const { data: profile, response } = await statscc.profiles.get(id).withResponse();
console.log(response.quota?.remaining);
```

With calls in flight at once, prefer `withResponse()`: `lastResponse` is whichever response arrived last.

## Pagination

Awaiting a list method gives one page. Iterating it with `for await` walks every item, fetching the next page as the
previous one runs out. `toArray({ maxItems })` collects items, and `pages()` walks whole pages.

```ts
for await (const entry of statscc.leaderboards.getRanked({ stat: "rp", platform: "pc" })) {
	console.log(entry.position, entry.profile.username);
}

const items = await statscc.items.search({ tags: ["black-ice"] }).toArray({ maxItems: 250 });

for await (const page of statscc.items.search({ per_page: 100 }).pages()) {
	console.log(page.pagination.page, "of", page.pagination.total_pages);
}

// Match history pages backwards through `before`, stopping at a short page
const recent = await statscc.profiles.listMatches(profileId, { playlist: "ranked" }).toArray({ maxItems: 100 });
```

Items and leaderboards advance `page` until `pagination.total_pages`. Match history passes the last match's id as
`before` until a page comes back shorter than `limit`, 20 by default. Webhook subscriptions follow `next_cursor` until
it is null, sending no `cursor` for the first page.

Each page is a request, and outside the webhook routes counts against the quota, so cap long walks with `maxItems`.

## Webhooks

### Verifying requests

stats.cc signs webhook requests by the [Standard Webhooks](https://www.standardwebhooks.com) specification.
`verifyWebhook` checks the signature against your endpoint's secret and the timestamp against a tolerance, then returns
the typed event. Pass the raw body: a parsed and re-serialized one will not verify.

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

`statscc.webhooks.verify(...)` does the same from a client. Requests older or newer than 5 minutes are refused; set
`tolerance` in seconds to change that. Answer with a 2xx quickly and do slow work afterwards: a request that fails or
times out after 10 s is retried, with the same `event.id`, so use it to skip duplicates. It is `evt_` and a ULID, such
as `evt_01jcq7w8zk5m3n4p6r8t0v2x4z`, and the `webhook-id` header carries the same value.

To check a request without parsing its body, such as to forward the body unchanged or to verify a body that is not a
stats.cc event, `verifyWebhookSignature` runs the same checks and resolves to the raw body as bytes. A client offers it
as `statscc.webhooks.verifySignature(...)`:

```ts
const body: Uint8Array = await verifyWebhookSignature({ payload, headers, secret: env.STATSCC_WEBHOOK_SECRET });
```

**Rolling a secret.** A roll keeps the old secret signing for the grace you choose, none, 1 hour or 24 hours, and until
then each request carries one signature per valid secret, so a receiver holding either secret keeps verifying. To switch
over without a gap, pass both:

```ts
await verifyWebhook({ payload, headers, secret: [env.STATSCC_WEBHOOK_SECRET_NEW, env.STATSCC_WEBHOOK_SECRET_OLD] });
```

### Subscribing profiles

An endpoint receives events for the profiles subscribed to it. Subscribe players as your bot meets them, with a secret
key holding the `webhooks` scope:

```ts
const [endpoint] = await statscc.webhooks.list();
if (endpoint === undefined) throw new Error("Add a webhook endpoint in the developer dashboard first");

const { added, already_subscribed } = await statscc.webhooks.profiles.add(endpoint.id, { profile_ids: [profileId] });

for await (const subscription of statscc.webhooks.profiles.list(endpoint.id)) {
	console.log(subscription.profile_id, subscription.created_at);
}

await statscc.webhooks.profiles.remove(endpoint.id, { profile_ids: [profileId] });
```

`add` and `remove` take 1 to 100 ids a call. Passing the application's subscription cap throws a `ConflictError` with
kind `subscription_limit_reached` and adds none. An endpoint the application does not own throws a `NotFoundError` with
kind `unknown_webhook`.

An endpoint's id is `wh_` and a ULID, such as `wh_01jcq7w8zk5m3n4p6r8t0v2x4z`, typed `WebhookId`. Anything else throws a
`ValidationError` whose issue has kind `invalid_id`.

## Types

Every schema of the API is exported as a type under its OpenAPI name, along with helpers that read an operation's types:

```ts
import type { FullProfileEntity, MatchDetailsEntity, QueryOf, ResponseOf } from "@stats-cc/sdk";

type MatchesQuery = QueryOf<"get_profile_matches">;
type Leaderboard = ResponseOf<"get_ranked_leaderboard">;
```

`paths`, `components` and `operations` are exported too, for use with tools such as `openapi-fetch`.

Ids are strings. The ones the developer platform hands out are a prefix and a 26-character ULID, and each has a named
alias: `RequestId` (`req_`), `WebhookId` (`wh_`) and `WebhookEventId` (`evt_`). Profile and match ids are UUIDs.

A field the document lists values for, such as an encounter's `type`, is typed as that union, so a `switch` over it can
be exhaustive. A value the API adds later still comes through as the string it sent, so keep a `default` branch where
one could arrive.

## Runtimes

The SDK uses only web platform APIs: `fetch`, `URL`, `AbortController`, `TextEncoder` and Web Crypto. It needs Node 20
or later, and works unchanged in browsers, Cloudflare Workers, Deno and Bun. In a browser, use a publishable key
(`scc_pub_`), never a secret one.

## Development

```sh
bun install
bun run generate             # regenerate src/generated/siege.ts from openapi/siege.json
bun run check                # everything CI runs: generate:check, lint, test, build, type, smoke and package tests
bun run style-check -- --fix # repair the trailing periods and blank lines the style check reports
```

The style rules are in [`.agents/rules/typescript-style.md`](../../.agents/rules/typescript-style.md). Tests answer
requests with bodies built from the OpenAPI document, or captured responses in `test/fixtures/`, and every TypeScript
sample in this README runs as a module in `test/readme/`.

## License

MIT
