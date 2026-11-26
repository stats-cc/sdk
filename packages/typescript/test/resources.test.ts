import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { StatsCC } from "../src/index.js";
import { clientReturning, json, mockFetch } from "./helpers.js";

const PROFILE = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92";
const MATCH = "7d1faf77-1b21-4ad3-b6df-3368e087a9f4";
const WEBHOOK = "wh_01jcq7w8zk5m3n4p6r8t0v2x4z";

interface Case {
	operation: string;
	call: (client: StatsCC) => PromiseLike<unknown>;
	method: string;
	path: string;
	/** Expected query parameters, an array for a parameter sent once per item. */
	query?: Record<string, string | string[]>;
	headers?: Record<string, string>;
	body?: unknown;
}

const CASES: Case[] = [
	{
		operation: "get_config",
		call: (c) => c.config.get({ locale: "fr" }),
		method: "GET",
		path: "/v2/config",
		headers: { "x-locale": "fr" },
	},
	{ operation: "get_config_objects", call: (c) => c.config.objects(), method: "GET", path: "/v2/config/objects" },
	{
		operation: "get_profile",
		call: (c) => c.profiles.get(PROFILE, { increment_views: false }),
		method: "GET",
		path: `/v2/profiles/${PROFILE}`,
		query: { increment_views: "false" },
	},
	{
		operation: "get_profile_by_username",
		call: (c) => c.profiles.getByUsername("pc", "Some Name/1"),
		method: "GET",
		path: "/v2/profiles/pc/Some%20Name%2F1",
	},
	{
		operation: "get_profile_by_vanity",
		call: (c) => c.profiles.getByVanity("nordwind"),
		method: "GET",
		path: "/v2/profiles/vanity/nordwind",
	},
	{
		operation: "search_profiles",
		call: (c) => c.profiles.search({ username: "nordwind", platform: "pc", limit: 5 }),
		method: "GET",
		path: "/v2/profiles/search",
		query: { username: "nordwind", platform: "pc", limit: "5" },
	},
	{
		operation: "batch_profiles",
		call: (c) => c.profiles.batch({ profile_ids: [PROFILE] }),
		method: "POST",
		path: "/v2/profiles/batch",
		body: { profile_ids: [PROFILE] },
	},
	{
		operation: "get_profile_summary",
		call: (c) => c.profiles.getSummary(PROFILE, { playlist: "ranked" }),
		method: "GET",
		path: `/v2/profiles/${PROFILE}/summary`,
		query: { playlist: "ranked" },
	},
	{
		operation: "get_profile_matches",
		call: (c) => c.profiles.listMatches(PROFILE, { season: "system-override", limit: 5 }),
		method: "GET",
		path: `/v2/profiles/${PROFILE}/matches`,
		query: { season: "system-override", limit: "5" },
	},
	{
		operation: "get_profile_encounters",
		call: (c) => c.profiles.listEncounters(PROFILE, { type: "enemy" }),
		method: "GET",
		path: `/v2/profiles/${PROFILE}/encounters`,
		query: { type: "enemy" },
	},
	{
		operation: "get_profile_maps",
		call: (c) => c.profiles.listMaps(PROFILE),
		method: "GET",
		path: `/v2/profiles/${PROFILE}/maps`,
	},
	{
		operation: "get_profile_operators",
		call: (c) => c.profiles.listOperators(PROFILE, { map: "club-house" }),
		method: "GET",
		path: `/v2/profiles/${PROFILE}/operators`,
		query: { map: "club-house" },
	},
	{
		operation: "get_profile_datacenters",
		call: (c) => c.profiles.listDatacenters(PROFILE),
		method: "GET",
		path: `/v2/profiles/${PROFILE}/datacenters`,
	},
	{
		operation: "get_profile_sessions",
		call: (c) => c.profiles.listSessions(PROFILE),
		method: "GET",
		path: `/v2/profiles/${PROFILE}/sessions`,
	},
	{
		operation: "update_profile",
		call: (c) => c.profiles.requestUpdate(PROFILE),
		method: "POST",
		path: `/v2/profiles/${PROFILE}/update`,
	},
	{ operation: "get_match", call: (c) => c.matches.get(MATCH), method: "GET", path: `/v2/matches/${MATCH}` },
	{
		operation: "batch_matches",
		call: (c) => c.matches.batch({ match_ids: [MATCH] }),
		method: "POST",
		path: "/v2/matches/batch",
		body: { match_ids: [MATCH] },
	},
	{ operation: "get_recent_matches", call: (c) => c.matches.listRecent(), method: "GET", path: "/v2/matches/recent" },
	{
		operation: "get_ranked_leaderboard",
		call: (c) => c.leaderboards.getRanked({ stat: "rp", platform: "pc", page: 2 }),
		method: "GET",
		path: "/v2/leaderboards/ranked",
		query: { stat: "rp", platform: "pc", page: "2" },
	},
	{
		operation: "get_standard_leaderboard",
		call: (c) => c.leaderboards.getStandard({ stat: "wins", platform: "all" }),
		method: "GET",
		path: "/v2/leaderboards/standard",
		query: { stat: "wins", platform: "all" },
	},
	{
		operation: "get_level_leaderboard",
		call: (c) => c.leaderboards.getLevel({ platform: "console" }),
		method: "GET",
		path: "/v2/leaderboards/level",
		query: { platform: "console" },
	},
	{
		operation: "get_mode_leaderboard",
		call: (c) => c.leaderboards.getMode("ranked-bomb", { stat: "kills", platform: "pc" }),
		method: "GET",
		path: "/v2/leaderboards/modes/ranked-bomb",
		query: { stat: "kills", platform: "pc" },
	},
	{
		operation: "get_playlist_leaderboard",
		call: (c) => c.leaderboards.getPlaylist("ranked", { stat: "rp", platform: "pc", region: "emea" }),
		method: "GET",
		path: "/v2/leaderboards/playlists/ranked",
		query: { stat: "rp", platform: "pc", region: "emea" },
	},
	{
		operation: "get_rank_distribution",
		call: (c) => c.distributions.getRanks({ platform: "pc" }),
		method: "GET",
		path: "/v2/distributions/ranks",
		query: { platform: "pc" },
	},
	{
		operation: "get_ban_timeline",
		call: (c) => c.bans.getTimeline({ interval: "day" }),
		method: "GET",
		path: "/v2/bans/timeline",
		query: { interval: "day" },
	},
	{
		operation: "search_items",
		call: (c) => c.items.search({ tags: ["Y8S3,Y8S4", "rarity_legendary"], sort: "name", per_page: 10 }),
		method: "GET",
		path: "/v2/items",
		query: { tags: ["Y8S3,Y8S4", "rarity_legendary"], sort: "name", per_page: "10" },
	},
	{ operation: "get_item", call: (c) => c.items.get("12345"), method: "GET", path: "/v2/items/12345" },
	{ operation: "list_webhooks", call: (c) => c.webhooks.list(), method: "GET", path: "/v2/webhooks" },
	{
		operation: "list_webhook_profiles",
		call: (c) => c.webhooks.profiles.list(WEBHOOK, { cursor: "abc" }),
		method: "GET",
		path: `/v2/webhooks/${WEBHOOK}/profiles`,
		query: { cursor: "abc" },
	},
	{
		operation: "add_webhook_profiles",
		call: (c) => c.webhooks.profiles.add(WEBHOOK, { profile_ids: [PROFILE] }),
		method: "PUT",
		path: `/v2/webhooks/${WEBHOOK}/profiles`,
		body: { profile_ids: [PROFILE] },
	},
	{
		operation: "remove_webhook_profiles",
		call: (c) => c.webhooks.profiles.remove(WEBHOOK, { profile_ids: [PROFILE] }),
		method: "DELETE",
		path: `/v2/webhooks/${WEBHOOK}/profiles`,
		body: { profile_ids: [PROFILE] },
	},
];

describe("resources", () => {
	it("cover every operation in openapi/siege.json", () => {
		const document = JSON.parse(readFileSync(new URL("../../../openapi/siege.json", import.meta.url), "utf8")) as {
			paths: Record<string, Record<string, { operationId: string }>>;
		};
		const operations = Object.values(document.paths).flatMap((item) =>
			Object.values(item).map((operation) => operation.operationId),
		);
		expect(CASES.map((c) => c.operation).toSorted()).toEqual(operations.toSorted());
	});

	describe.each(CASES)("$operation", (testCase) => {
		it(`sends ${testCase.method} ${testCase.path}`, async () => {
			const body = { ok: testCase.operation };
			const { client, requests } = clientReturning(body);

			const result = await testCase.call(client);

			expect(result).toEqual(body);
			expect(requests).toHaveLength(1);
			const [request] = requests;
			expect(request?.method).toBe(testCase.method);
			expect(`${request?.url.origin}${request?.url.pathname}`).toBe(`https://api.stats.cc/siege${testCase.path}`);
			const expected = Object.entries(testCase.query ?? {}).flatMap(([key, value]) =>
				(Array.isArray(value) ? value : [value]).map((item) => [key, item]),
			);
			expect([...(request?.url.searchParams ?? [])].toSorted()).toEqual(expected.toSorted());
			expect(request?.headers.get("x-api-key")).toBe("scc_test");
			expect(request?.body).toEqual(testCase.body);
			expect(request?.headers.get("content-type")).toBe(testCase.body === undefined ? null : "application/json");
			for (const [name, value] of Object.entries(testCase.headers ?? {})) {
				expect(request?.headers.get(name)).toBe(value);
			}
		});
	});

	it("resolves a 204 to undefined", async () => {
		const { fetch } = mockFetch(() => new Response(null, { status: 204 }));
		const { StatsCC } = await import("../src/index.js");
		const client = new StatsCC("scc_test", { fetch });
		await expect(client.profiles.requestUpdate(PROFILE)).resolves.toBeUndefined();
	});

	it("leaves out the locale header when none is given", async () => {
		const { client, requests } = clientReturning({});
		await client.config.get();
		expect(requests[0]?.headers.has("x-locale")).toBe(false);
	});

	it("returns non-JSON success bodies as text", async () => {
		const { fetch } = mockFetch(() => new Response("plain", { headers: { "content-type": "text/plain" } }));
		const { StatsCC } = await import("../src/index.js");
		await expect(new StatsCC(undefined, { fetch }).config.get()).resolves.toBe("plain");
	});

	it("keeps JSON response fields untouched", async () => {
		const { fetch } = mockFetch(() => json({ is_cheating_banned: true, nested: { snake_case: 1 } }));
		const { StatsCC } = await import("../src/index.js");
		await expect(new StatsCC(undefined, { fetch }).profiles.get(PROFILE)).resolves.toEqual({
			is_cheating_banned: true,
			nested: { snake_case: 1 },
		});
	});
});
