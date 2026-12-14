// Compiles the public surface, as a consumer imports it from the built package, under the strictest settings. It
// never runs: `bun moon run typescript:test-types` type-checks it after building the package

import {
	APIError,
	MissingScopeError,
	NotFoundError,
	QuotaExceededError,
	RateLimitError,
	StatsCC,
	ValidationError,
	verifyWebhook,
	verifyWebhookSignature,
	type APIErrorInit,
	type APIPromise,
	type ClientOptions,
	type FullProfileEntity,
	type ItemEntity,
	type LeaderboardEntryEntity,
	type PagePromise,
	type Quota,
	type RateLimit,
	type RequestId,
	type RequestOptions,
	type WebhookEntity,
	type WebhookEvent,
	type WebhookEventId,
	type WebhookId,
} from "@stats-cc/sdk";

type Equal<A, B> = (<T>() => T extends A ? 1 : 2) extends <T>() => T extends B ? 1 : 2 ? true : false;
function assertType<T extends true>(value: T): T {
	return value;
}

const options: ClientOptions = {
	baseURL: "https://api.stats.cc/siege",
	fetch: globalThis.fetch,
	timeout: 10_000,
	maxRetries: 3,
	maxRetryDelay: 30_000,
	headers: { "x-team": "a" },
};

const client = new StatsCC("scc_...", options);
export const publishable = new StatsCC("scc_pub_...");
// @ts-expect-error The key is the first argument, not an option
export const keyInOptions = new StatsCC(undefined, { apiKey: "scc_..." });
export const fromEnvironment = new StatsCC();
export const keyless = new StatsCC(null);
declare const maybeKey: string | undefined;
export const fromMaybe = new StatsCC(maybeKey, { timeout: undefined });

const perRequest: RequestOptions = { timeout: 5_000, signal: new AbortController().signal, headers: {}, maxRetries: 0 };

export async function surface(): Promise<void> {
	const profile = await client.profiles.get("id", { increment_views: false }, perRequest);
	assertType<Equal<typeof profile, FullProfileEntity>>(true);
	const id: string = profile.id;
	const username: string = profile.username;

	const pending: APIPromise<FullProfileEntity> = client.profiles.getByUsername("pc", "Nordwind");
	const promise: Promise<FullProfileEntity> = pending;
	const { data, response } = await pending.withResponse();
	const fromResponse: FullProfileEntity = data;
	const requestId: RequestId | null = response.requestId;
	const rateLimit: RateLimit | null = response.rateLimit;
	const quota: Quota | null = client.lastResponse?.quota ?? null;
	const resetAt: Date | undefined = quota?.resetAt;

	// @ts-expect-error search needs its query
	client.profiles.search();
	// @ts-expect-error platform is required
	client.profiles.search({ username: "Nordwind" });
	// @ts-expect-error query parameters are checked against the document
	client.profiles.get("id", { increment_views: "yes" });
	// @ts-expect-error unknown query parameters are refused
	client.items.search({ rarity: "legendary" });

	const batch: FullProfileEntity[] = await client.profiles.batch({ profile_ids: [id] });
	const queued: void = await client.profiles.requestUpdate(id);

	const items: PagePromise<object, unknown, ItemEntity> = client.items.search({ tags: ["a"], per_page: 100 });

	for await (const item of client.items.search({ name: "ice" })) {
		const itemId: string = item.id;
		void itemId;
	}

	const entries: LeaderboardEntryEntity[] = await client.leaderboards
		.getRanked({ stat: "rp", platform: "pc" })
		.toArray({ maxItems: 100 });

	const firstPage = await client.leaderboards.getPlaylist("ranked", { stat: "rp", platform: "pc" });
	const lastUpdated: string = firstPage.last_updated;

	for await (const match of client.profiles.listMatches(id, { playlist: "ranked" })) {
		const matchId: string = match.id;
		void matchId;
	}

	const endpoints: WebhookEntity[] = await client.webhooks.list();
	const webhookId: WebhookId = endpoints[0]?.id ?? "wh_01jcq7w8zk5m3n4p6r8t0v2x4z";
	const added: number = (await client.webhooks.profiles.add(webhookId, { profile_ids: [id] })).already_subscribed;
	const removed: number = (await client.webhooks.profiles.remove(webhookId, { profile_ids: [id] })).removed;

	for await (const subscription of client.webhooks.profiles.list(webhookId)) {
		const subscribed: string = subscription.profile_id;
		void subscribed;
	}

	const event: WebhookEvent = await verifyWebhook({
		payload: "{}",
		headers: new Headers(),
		secret: ["whsec_old", "whsec_new"],
		tolerance: 300,
	});

	const eventId: WebhookEventId = event.id;
	void eventId;
	switch (event.type) {
		case "match.ended": {
			const kills: number | undefined = event.data.profiles[0]?.kills;
			const change: number | undefined = event.data.profiles[0]?.rank_points_change;
			const queue: string | undefined = event.data.profiles[0]?.mode;
			const playlist: string | undefined = event.data.profiles[0]?.playlist;
			const rank: string | undefined = event.data.profiles[0]?.rank;
			const points: number | undefined = event.data.profiles[0]?.rank_points;
			const datacenter: string | undefined = event.data.datacenter;
			const reason: string | undefined = event.data.end_reason;
			void [kills, change, queue, playlist, rank, points, datacenter, reason];
			break;
		}
		case "profile.updated": {
			const rank: string | undefined = event.data.ranks[0]?.rank;
			void rank;
			break;
		}
		default: {
			const exhaustive: never = event;
			void exhaustive;
		}
	}

	await client.webhooks.verify({ payload: new Uint8Array(), headers: { "webhook-id": "x" }, secret: "whsec_x" });
	const raw: Uint8Array = await verifyWebhookSignature({ payload: "{}", headers: new Headers(), secret: "whsec_x" });
	const viaClient: Uint8Array = await client.webhooks.verifySignature({
		payload: raw,
		headers: {},
		secret: "whsec_x",
	});

	void viaClient;

	try {
		await client.matches.get("id");
	} catch (error) {
		if (error instanceof RateLimitError) {
			const wait: number | null = error.retryAfter;
			void wait;
		} else if (error instanceof QuotaExceededError) {
			const reset: Date | undefined = error.quota?.resetAt;
			const wait: number | null = error.retryAfter;
			void [reset, wait];
		} else if (error instanceof ValidationError) {
			const path: (string | number)[] | undefined = error.issues[0]?.path;
			void path;
		} else if (error instanceof MissingScopeError || error instanceof NotFoundError) {
			const status: number = error.status;
			void status;
		} else if (error instanceof APIError) {
			const kind: string = error.kind;
			const errorRequestId: RequestId | null = error.requestId;
			void [kind, errorRequestId];
		}
	}

	const init: APIErrorInit = {
		status: 429,
		headers: new Headers({ "retry-after": "5" }),
		body: null,
		rateLimit,
		quota: null,
	};

	const constructed: number | null = new RateLimitError("slow down", "rate_limited", init).retryAfter;
	void constructed;

	void [username, promise, fromResponse, requestId, rateLimit, resetAt, batch, queued, items, entries];
	void [lastUpdated, endpoints, added, removed];
}
