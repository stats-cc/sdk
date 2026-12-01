import { describe, expect, it } from "vitest";
import { StatsCC } from "../src/index.js";
import { documentBody } from "./document.js";
import { fixture, fixtureResponse, json, recordingFetch } from "./helpers.js";

const PROFILE = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92";
const WEBHOOK = "wh_01jcq7w8zk5m3n4p6r8t0v2x4z";

interface Page<TItem> {
	pagination: { page: number; total_pages: number };
	items: TItem[];
	entries: TItem[];
}

/** A page of `operationId` as the document describes it, holding `count` copies of its item marked by `mark` */
function documentPage(operationId: string, list: "items" | "entries", page: number, totalPages: number, count = 2) {
	const base = documentBody(operationId) as Page<Record<string, unknown>>;
	const [item] = base[list];
	const marked = Array.from({ length: count }, (_, index) => ({
		...item,
		id: `${page}-${index}`,
		position: page * 10 + index,
	}));

	return { ...base, [list]: marked, pagination: { ...base.pagination, page, total_pages: totalPages } };
}

/** A page of match history: `ids.length` copies of the documented match, one per id */
function matchHistory(...ids: string[]) {
	const [match] = documentBody("get_profile_matches") as Record<string, unknown>[];
	return ids.map((id) => ({ ...match, id }));
}

/** A page of webhook subscriptions, each profile id once, then the cursor to the next page */
function subscriptions(profileIds: string[], nextCursor: string | null) {
	const page = documentBody("list_webhook_profiles") as { profiles: Record<string, unknown>[] };
	const [subscription] = page.profiles;
	return {
		...page,
		profiles: profileIds.map((profile_id) => ({ ...subscription, profile_id })),
		next_cursor: nextCursor,
	};
}

function pageNumber(url: URL): number {
	return Number(url.searchParams.get("page") ?? "1");
}

describe("pagination", () => {
	it("awaits to the first page", async () => {
		const first = documentPage("search_items", "items", 1, 3);
		const { fetch, requests } = recordingFetch([json(first)]);
		await expect(new StatsCC("scc_test", { fetch }).items.search({ name: "black ice" })).resolves.toEqual(first);
		expect(requests).toHaveLength(1);
	});

	it("walks every item of a page-numbered list, keeping the query", async () => {
		const { fetch, requests } = recordingFetch((request) =>
			json(documentPage("search_items", "items", pageNumber(request.url), 3)),
		);

		const ids: unknown[] = [];

		for await (const item of new StatsCC("scc_test", { fetch }).items.search({ per_page: 2, name: "x" })) {
			ids.push(item.id);
		}

		expect(ids).toEqual(["1-0", "1-1", "2-0", "2-1", "3-0", "3-1"]);
		expect(requests.map((r) => r.url.searchParams.get("page"))).toEqual([null, "2", "3"]);
		expect(requests.every((r) => r.url.searchParams.get("name") === "x")).toBe(true);
	});

	it("starts from the page asked for", async () => {
		const { fetch, requests } = recordingFetch((request) =>
			json(documentPage("get_ranked_leaderboard", "entries", pageNumber(request.url), 3, 1)),
		);

		const entries = await new StatsCC("scc_test", { fetch }).leaderboards
			.getRanked({ stat: "rp", platform: "pc", page: 2 })
			.toArray();

		expect(entries.map((entry) => entry.position)).toEqual([20, 30]);
		expect(requests).toHaveLength(2);
	});

	it("moves on from the page asked for even when a response repeats an earlier page number", async () => {
		const { fetch, requests } = recordingFetch(() =>
			json(documentPage("get_level_leaderboard", "entries", 1, 3, 1)),
		);

		await new StatsCC("scc_test", { fetch }).leaderboards.getLevel({ platform: "pc" }).toArray();
		expect(requests.map((r) => r.url.searchParams.get("page"))).toEqual([null, "2", "3"]);
	});

	it("stops at maxItems without fetching further pages", async () => {
		const { fetch, requests } = recordingFetch((request) =>
			json(documentPage("get_level_leaderboard", "entries", pageNumber(request.url), 50)),
		);

		const entries = await new StatsCC("scc_test", { fetch }).leaderboards
			.getLevel({ platform: "pc" })
			.toArray({ maxItems: 3 });

		expect(entries.map((entry) => entry.position)).toEqual([10, 11, 20]);
		expect(requests).toHaveLength(2);
	});

	it("yields nothing for an empty list", async () => {
		const { fetch } = recordingFetch([json(documentPage("search_items", "items", 1, 0, 0))]);
		expect(await new StatsCC("scc_test", { fetch }).items.search().toArray()).toEqual([]);
	});

	it("walks match history backwards with before, until a short page", async () => {
		const { fetch, requests } = recordingFetch([
			json(matchHistory("m1", "m2")),
			json(matchHistory("m3", "m4")),
			fixtureResponse("profile-matches-short-page"),
		]);

		const matches = await new StatsCC("scc_test", { fetch }).profiles
			.listMatches(PROFILE, { limit: 2, playlist: "ranked" })
			.toArray();

		const [captured] = fixture("profile-matches-short-page").body as { id: string }[];
		expect(matches.map((m) => m.id)).toEqual(["m1", "m2", "m3", "m4", captured?.id]);
		expect(requests.map((r) => r.url.searchParams.get("before"))).toEqual([null, "m2", "m4"]);
		expect(requests.every((r) => r.url.searchParams.get("playlist") === "ranked")).toBe(true);
	});

	it("assumes the API's page size of 20 for match history without a limit", async () => {
		const full = matchHistory(...Array.from({ length: 20 }, (_, i) => `m${i}`));
		const { fetch, requests } = recordingFetch([json(full), json([])]);
		const matches = await new StatsCC("scc_test", { fetch }).profiles.listMatches(PROFILE).toArray();
		expect(matches).toHaveLength(20);
		expect(requests[1]?.url.searchParams.get("before")).toBe("m19");
	});

	it("stops match history when a page ends on the match it was asked to go before", async () => {
		const { fetch, requests } = recordingFetch(() => json(matchHistory("m1", "m2")));
		await new StatsCC("scc_test", { fetch }).profiles.listMatches(PROFILE, { limit: 2 }).toArray();
		expect(requests).toHaveLength(2);
	});

	it("walks webhook subscriptions by cursor, sending none for the first page", async () => {
		const { fetch, requests } = recordingFetch([
			json(subscriptions(["p1"], "c2")),
			json(subscriptions(["p2"], null)),
		]);

		const profiles = await new StatsCC("scc_test", { fetch }).webhooks.profiles.list(WEBHOOK).toArray();
		expect(profiles.map((p) => p.profile_id)).toEqual(["p1", "p2"]);
		expect(requests.map((r) => r.url.search)).toEqual(["", "?cursor=c2"]);
	});

	it("stops webhook subscriptions when the cursor repeats", async () => {
		const { fetch, requests } = recordingFetch(() => json(subscriptions(["p1"], "c2")));
		await new StatsCC("scc_test", { fetch }).webhooks.profiles.list(WEBHOOK).toArray();
		expect(requests).toHaveLength(2);
	});

	it("walks pages themselves with pages()", async () => {
		const { fetch } = recordingFetch((request) =>
			json(documentPage("search_items", "items", pageNumber(request.url), 2)),
		);

		const pages: number[] = [];

		for await (const page of new StatsCC("scc_test", { fetch }).items.search().pages()) {
			pages.push(page.pagination.page);
		}

		expect(pages).toEqual([1, 2]);
	});

	it("gives the first page's response state", async () => {
		const { fetch } = recordingFetch([fixtureResponse("profile-matches-short-page")]);
		const { response } = await new StatsCC("scc_test", { fetch }).profiles.listMatches(PROFILE).withResponse();
		expect(response.requestId).toBe(fixture("profile-matches-short-page").headers["x-request-id"]);
		expect(response.quota?.remaining).toBe(136);
	});
});
