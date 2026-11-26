import { describe, expect, it } from "vitest";
import { StatsCC } from "../src/index.js";
import { json, mockFetch } from "./helpers.js";

const PROFILE = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92";

function pagination(page: number, totalPages: number) {
	return { page, per_page: 2, total_items: totalPages * 2, total_pages: totalPages };
}

describe("pagination", () => {
	it("awaits to the first page", async () => {
		const { fetch, requests } = mockFetch([json({ items: [{ id: "1" }], pagination: pagination(1, 3) })]);
		const page = await new StatsCC(undefined, { fetch }).items.search({ name: "black ice" });
		expect(page.items).toEqual([{ id: "1" }]);
		expect(requests).toHaveLength(1);
	});

	it("walks every item of a page-numbered list", async () => {
		const { fetch, requests } = mockFetch((request) => {
			const page = Number(request.url.searchParams.get("page") ?? "1");
			return json({ items: [{ id: `${page}a` }, { id: `${page}b` }], pagination: pagination(page, 3) });
		});
		const ids: string[] = [];
		for await (const item of new StatsCC(undefined, { fetch }).items.search({ per_page: 2, name: "x" }))
			ids.push(item.id);
		expect(ids).toEqual(["1a", "1b", "2a", "2b", "3a", "3b"]);
		expect(requests.map((r) => r.url.searchParams.get("page"))).toEqual([null, "2", "3"]);
		expect(requests.every((r) => r.url.searchParams.get("name") === "x")).toBe(true);
	});

	it("starts from the page asked for", async () => {
		const { fetch, requests } = mockFetch((request) => {
			const page = Number(request.url.searchParams.get("page"));
			return json({ entries: [{ position: page }], pagination: pagination(page, 3) });
		});
		const entries = await new StatsCC(undefined, { fetch }).leaderboards
			.getRanked({ stat: "rp", platform: "pc", page: 2 })
			.toArray();
		expect(entries).toEqual([{ position: 2 }, { position: 3 }]);
		expect(requests).toHaveLength(2);
	});

	it("stops at maxItems without fetching further pages", async () => {
		const { fetch, requests } = mockFetch((request) => {
			const page = Number(request.url.searchParams.get("page") ?? "1");
			return json({
				entries: [{ position: page * 2 - 1 }, { position: page * 2 }],
				pagination: pagination(page, 50),
			});
		});
		const entries = await new StatsCC(undefined, { fetch }).leaderboards
			.getLevel({ platform: "pc" })
			.toArray({ maxItems: 3 });
		expect(entries.map((e) => e.position)).toEqual([1, 2, 3]);
		expect(requests).toHaveLength(2);
	});

	it("yields nothing for an empty list", async () => {
		const { fetch } = mockFetch([json({ items: [], pagination: pagination(1, 0) })]);
		expect(await new StatsCC(undefined, { fetch }).items.search().toArray()).toEqual([]);
	});

	it("walks match history backwards with before, until a short page", async () => {
		const { fetch, requests } = mockFetch([
			json([{ id: "m1" }, { id: "m2" }]),
			json([{ id: "m3" }, { id: "m4" }]),
			json([{ id: "m5" }]),
		]);
		const matches = await new StatsCC("scc_test", { fetch }).profiles
			.listMatches(PROFILE, { limit: 2, playlist: "ranked" })
			.toArray();
		expect(matches.map((m) => m.id)).toEqual(["m1", "m2", "m3", "m4", "m5"]);
		expect(requests.map((r) => r.url.searchParams.get("before"))).toEqual([null, "m2", "m4"]);
		expect(requests.every((r) => r.url.searchParams.get("playlist") === "ranked")).toBe(true);
	});

	it("assumes the API's page size of 20 for match history without a limit", async () => {
		const full = Array.from({ length: 20 }, (_, i) => ({ id: `m${i}` }));
		const { fetch, requests } = mockFetch([json(full), json([])]);
		const matches = await new StatsCC("scc_test", { fetch }).profiles.listMatches(PROFILE).toArray();
		expect(matches).toHaveLength(20);
		expect(requests[1]?.url.searchParams.get("before")).toBe("m19");
	});

	it("walks webhook subscriptions by cursor", async () => {
		const { fetch, requests } = mockFetch([
			json({ profiles: [{ profile_id: "p1", created_at: "2026-11-12T00:00:00Z" }], next_cursor: "c2" }),
			json({ profiles: [{ profile_id: "p2", created_at: "2026-11-12T00:00:00Z" }], next_cursor: null }),
		]);
		const profiles = await new StatsCC("scc_test", { fetch }).webhooks.profiles.list("wh_1").toArray();
		expect(profiles.map((p) => p.profile_id)).toEqual(["p1", "p2"]);
		expect(requests.map((r) => r.url.search)).toEqual(["", "?cursor=c2"]);
	});

	it("walks pages themselves with pages()", async () => {
		const { fetch } = mockFetch((request) => {
			const page = Number(request.url.searchParams.get("page") ?? "1");
			return json({ items: [{ id: String(page) }], pagination: pagination(page, 2) });
		});
		const pages = [];
		for await (const page of new StatsCC(undefined, { fetch }).items.search().pages())
			pages.push(page.pagination.page);
		expect(pages).toEqual([1, 2]);
	});

	it("gives the first page's response metadata", async () => {
		const { fetch } = mockFetch([
			json(
				{ items: [], pagination: pagination(1, 0) },
				{ headers: { "x-request-id": "req_01jcq7w8zk5m3n4p6r8t0v2x4y" } },
			),
		]);
		const { response } = await new StatsCC(undefined, { fetch }).items.search().withResponse();
		expect(response.requestId).toBe("req_01jcq7w8zk5m3n4p6r8t0v2x4y");
	});
});
