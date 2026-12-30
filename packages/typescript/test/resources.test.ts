import { describe, expect, it } from "vitest";
import { StatsCC } from "../src/index.js";
import { documentBody, documentResponse, ROUTES } from "./document.js";
import { recordingFetch } from "./helpers.js";

const PROFILE = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92";
const MATCH = "7d1faf77-1b21-4ad3-b6df-3368e087a9f4";
const WEBHOOK = "wh_01jcq7w8zk5m3n4p6r8t0v2x4z";

/** One operation, called the way a developer would, and the request it must send */
interface Case {
	operation: string;
	call: (client: StatsCC) => PromiseLike<unknown>;
	method: string;
	path: string;
	/** Expected query parameters, an array for a parameter sent once per item */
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
		call: (c) => c.profiles.listSessions(PROFILE, { playlist: "ranked-solo" }),
		method: "GET",
		path: `/v2/profiles/${PROFILE}/sessions`,
		query: { playlist: "ranked-solo" },
	},
	{
		operation: "get_profile_wrapped",
		call: (c) => c.profiles.getWrapped(PROFILE),
		method: "GET",
		path: `/v2/profiles/${PROFILE}/wrapped`,
	},
	{
		operation: "get_profile_wrapped_platforms",
		call: (c) => c.profiles.listWrappedPlatforms(PROFILE),
		method: "GET",
		path: `/v2/profiles/${PROFILE}/wrapped/platforms`,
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
		call: (c) => c.distributions.getRanks({ platform: "pc", playlist: "ranked-solo" }),
		method: "GET",
		path: "/v2/distributions/ranks",
		query: { platform: "pc", playlist: "ranked-solo" },
	},
	{
		operation: "get_community_wrapped",
		call: (c) => c.distributions.getWrapped(),
		method: "GET",
		path: "/v2/distributions/wrapped",
	},
	{ operation: "get_stats", call: (c) => c.stats.get(), method: "GET", path: "/v2/stats" },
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
	it("cover every operation in the document, each on the document's route", () => {
		expect(CASES.map((c) => c.operation).toSorted()).toEqual(ROUTES.map((route) => route.operationId).toSorted());

		for (const testCase of CASES) {
			const route = ROUTES.find((candidate) => candidate.operationId === testCase.operation);
			const template = new RegExp(`^${route?.path.replace(/{[^}]+}/g, "[^/]+")}$`);
			expect(testCase.method, testCase.operation).toBe(route?.method.toUpperCase());
			expect(testCase.path, testCase.operation).toMatch(template);
		}
	});

	describe.each(CASES)("$operation", (testCase) => {
		it(`sends ${testCase.method} ${testCase.path} and returns the documented body`, async () => {
			const noContent = testCase.operation === "update_profile";
			const { fetch, requests } = recordingFetch(() =>
				noContent ? new Response(null, { status: 204 }) : documentResponse(testCase.operation),
			);

			const result = await testCase.call(new StatsCC("scc_test", { fetch }));

			expect(result).toEqual(noContent ? undefined : documentBody(testCase.operation));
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

	it("leaves out the locale header when none is given", async () => {
		const { fetch, requests } = recordingFetch(() => documentResponse("get_config"));
		await new StatsCC("scc_test", { fetch }).config.get();
		expect(requests[0]?.headers.has("x-locale")).toBe(false);
	});

	it("returns a success body that is not JSON as text", async () => {
		const { fetch } = recordingFetch(() => new Response("plain", { headers: { "content-type": "text/plain" } }));
		await expect(new StatsCC("scc_test", { fetch }).config.get()).resolves.toBe("plain");
	});

	it("throws on a success that claims JSON and is not", async () => {
		const { fetch } = recordingFetch(() => new Response("{", { headers: { "content-type": "application/json" } }));
		await expect(new StatsCC("scc_test", { fetch, maxRetries: 0 }).config.get()).rejects.toThrow(/not JSON/);
	});
});
