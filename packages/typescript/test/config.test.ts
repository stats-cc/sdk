import { afterEach, describe, expect, it, vi } from "vitest";
import {
	ALL_PLATFORM_FAMILIES,
	PlatformFamilySlug,
	RankSlug,
	SiegeConfig,
	StatsCC,
	StatsCCError,
	type ConfigCacheOptions,
	type ConfigEntity,
} from "../src/index.js";
import { documentResponse } from "./document.js";
import { fixture, fixtureResponse, recordingFetch } from "./helpers.js";

const HOUR_MS = 3_600_000;

afterEach(() => {
	vi.useRealTimers();
});

/** A client with the cache on, answering from `responses` in order, on a clock the test moves */
function cachingClient(responses: Response[], options: ConfigCacheOptions = {}) {
	const clock = { now: new Date("2026-12-02T12:00:00Z") };
	const { fetch, requests } = recordingFetch(responses);
	const errors: StatsCCError[] = [];
	const client = new StatsCC("scc_test", {
		fetch,
		maxRetries: 0,
		configCache: { now: () => clock.now, onRefreshError: (error) => errors.push(error), ...options },
	});

	/** Moves the clock forward */
	const advance = (ms: number) => {
		clock.now = new Date(clock.now.getTime() + ms);
	};

	return { client, requests, errors, advance };
}

/** The documented config response, `count` times */
function configResponses(count: number): Response[] {
	return Array.from({ length: count }, () => documentResponse("get_config"));
}

describe("config.cached", () => {
	it("fetches once, then serves the copy without a request", async () => {
		const { client, requests } = cachingClient(configResponses(1));
		const first = await client.config.cached();

		expect(await client.config.cached()).toBe(first);
		expect(await client.config.cached()).toBe(first);
		expect(requests).toHaveLength(1);
	});

	it("makes one request for callers that ask while a fetch runs", async () => {
		const { client, requests } = cachingClient(configResponses(1));
		const copies = await Promise.all([client.config.cached(), client.config.cached(), client.config.refresh()]);

		expect(new Set(copies).size).toBe(1);
		expect(requests).toHaveLength(1);
	});

	it("refetches once the copy is older than the refresh interval", async () => {
		const { client, requests, advance } = cachingClient(configResponses(2), { refreshInterval: 60_000 });
		const first = await client.config.cached();
		advance(60_000);
		expect(await client.config.cached()).toBe(first);
		advance(1);
		const second = await client.config.cached();

		expect(second).not.toBe(first);
		expect(second.fetchedAt.getTime() - first.fetchedAt.getTime()).toBe(60_001);
		expect(requests).toHaveLength(2);
	});

	it("keeps an hour's copy by default", async () => {
		const { client, requests, advance } = cachingClient(configResponses(2));
		await client.config.cached();
		advance(HOUR_MS);
		await client.config.cached();
		expect(requests).toHaveLength(1);
		advance(1);
		await client.config.cached();
		expect(requests).toHaveLength(2);
	});

	it("serves the old copy when a refetch fails, passing the error to onRefreshError", async () => {
		const { client, errors, advance } = cachingClient([
			documentResponse("get_config"),
			fixtureResponse("unauthorized"),
		]);

		const first = await client.config.cached();
		advance(HOUR_MS + 1);

		expect(await client.config.cached()).toBe(first);
		expect(errors.map((error) => error.name)).toEqual(["AuthenticationError"]);
	});

	it("waits a minute after a failed refetch before trying again, serving the old copy meanwhile", async () => {
		const { client, requests, errors, advance } = cachingClient([
			documentResponse("get_config"),
			fixtureResponse("unauthorized"),
			fixtureResponse("unauthorized"),
			documentResponse("get_config"),
		]);

		const first = await client.config.cached();
		advance(HOUR_MS + 1);
		expect(await client.config.cached()).toBe(first);
		advance(59_999);
		expect(await client.config.cached()).toBe(first);
		expect(requests).toHaveLength(2);

		advance(1);
		expect(await client.config.cached()).toBe(first);
		advance(60_000);
		const next = await client.config.cached();

		expect(next).not.toBe(first);
		expect(requests).toHaveLength(4);
		expect(errors).toHaveLength(2);
	});

	it("reports a failed refetch once, however many callers waited on it", async () => {
		const { client, errors, advance } = cachingClient([
			documentResponse("get_config"),
			fixtureResponse("unauthorized"),
		]);

		const first = await client.config.cached();
		advance(HOUR_MS + 1);
		const copies = await Promise.all([client.config.cached(), client.config.cached(), client.config.cached()]);

		expect(copies).toEqual([first, first, first]);
		expect(errors).toHaveLength(1);
	});

	it("throws the error when there is no copy to fall back on", async () => {
		const { client, errors } = cachingClient([fixtureResponse("unauthorized")]);

		await expect(client.config.cached()).rejects.toMatchObject({ name: "AuthenticationError" });
		expect(errors).toEqual([]);
	});

	it("fetches in the locale the options name", async () => {
		const { client, requests } = cachingClient(configResponses(1), { locale: "fr" });
		await client.config.cached();
		expect(requests[0]?.headers.get("x-locale")).toBe("fr");
	});
});

describe("config.refresh", () => {
	it("fetches a new copy even when the cached one is current", async () => {
		const { client, requests } = cachingClient(configResponses(2));
		const first = await client.config.cached();
		const second = await client.config.refresh();

		expect(second).not.toBe(first);
		expect(await client.config.cached()).toBe(second);
		expect(requests).toHaveLength(2);
	});

	it("throws the fetch's error and keeps the old copy", async () => {
		const { client, errors } = cachingClient([documentResponse("get_config"), fixtureResponse("unauthorized")]);
		const first = await client.config.cached();

		await expect(client.config.refresh()).rejects.toMatchObject({ name: "AuthenticationError" });
		expect(await client.config.cached()).toBe(first);
		expect(errors).toEqual([]);
	});
});

describe("config.startBackgroundRefresh", () => {
	it("fetches at once without a copy, then every interval until stopped", async () => {
		vi.useFakeTimers();
		const { client, requests } = cachingClient(configResponses(3), { refreshInterval: 60_000 });
		const refresh = client.config.startBackgroundRefresh();
		await vi.advanceTimersByTimeAsync(0);
		expect(requests).toHaveLength(1);
		await vi.advanceTimersByTimeAsync(60_000);
		expect(requests).toHaveLength(2);
		refresh.stop();
		await vi.advanceTimersByTimeAsync(120_000);
		expect(requests).toHaveLength(2);
	});

	it("waits an interval when a copy is cached, and stops at the end of a using block", async () => {
		vi.useFakeTimers();
		const { client, requests } = cachingClient(configResponses(3), { refreshInterval: 60_000 });
		await client.config.cached();

		{
			using refresh = client.config.startBackgroundRefresh();
			void refresh;
			await vi.advanceTimersByTimeAsync(59_999);
			expect(requests).toHaveLength(1);
			await vi.advanceTimersByTimeAsync(1);
			expect(requests).toHaveLength(2);
		}

		await vi.advanceTimersByTimeAsync(120_000);
		expect(requests).toHaveLength(2);
	});

	it("sends each failure to onRefreshError and keeps going", async () => {
		vi.useFakeTimers();
		const responses = [fixtureResponse("unauthorized"), documentResponse("get_config")];
		const { client, requests, errors } = cachingClient(responses, { refreshInterval: 60_000 });
		const refresh = client.config.startBackgroundRefresh();
		await vi.advanceTimersByTimeAsync(60_000);
		refresh.stop();

		expect(errors.map((error) => error.name)).toEqual(["AuthenticationError"]);
		expect(requests).toHaveLength(2);
		expect(await client.config.cached()).toBeInstanceOf(SiegeConfig);
	});
});

describe("ConfigCacheOptions", () => {
	it("refuses a refresh interval that is not a positive number", () => {
		for (const refreshInterval of [0, -1, Number.NaN]) {
			expect(() => new StatsCC("scc_test", { configCache: { refreshInterval } })).toThrow(RangeError);
		}
	});
});

describe("the config cache turned off", () => {
	it("refuses every cache call with a StatsCCError, and still fetches with get", async () => {
		const { fetch, requests } = recordingFetch(configResponses(1));
		const client = new StatsCC("scc_test", { fetch, configCache: false });

		await expect(client.config.cached()).rejects.toBeInstanceOf(StatsCCError);
		await expect(client.config.refresh()).rejects.toBeInstanceOf(StatsCCError);
		expect(() => client.config.startBackgroundRefresh()).toThrow(StatsCCError);
		await client.config.get();
		expect(requests).toHaveLength(1);
	});

	it("is off by default", async () => {
		await expect(new StatsCC("scc_test").config.cached()).rejects.toBeInstanceOf(StatsCCError);
	});
});

describe("SiegeConfig", () => {
	const config = SiegeConfig.from(fixture("config").body as ConfigEntity, new Date("2026-12-02T17:17:53Z"));
	const { slugs } = config.data.constants;

	it("looks up an entry by the slug a response carries", () => {
		const season = config.season(slugs.current_season);
		const rank = season?.ranks.map((slug) => config.rank(slug)).find((entry) => entry?.display === "Gold II");

		expect(season?.display).toBe("Vital Signal");
		expect(rank && config.rankTier(rank.tier)?.slug).toBe("gold");
		expect(config.playlist(slugs.ranked_playlist)?.slug).toBe("ranked");
		expect(slugs.cheating_game_ban_reasons.map((slug) => config.banReason(slug)?.slug)).toEqual([
			"battleye",
			"cheating",
		]);
	});

	it("looks up a slug made from a string", () => {
		expect(config.rank(RankSlug("v7-champion-i"))?.display).toBe("Champion I");
		expect(config.platformFamily(PlatformFamilySlug("pc"))?.slug).toBe("pc");
	});

	it("finds nothing for an unknown slug, an inherited key or an extra parameter value", () => {
		expect(config.rank(RankSlug("v99-unknown"))).toBeUndefined();
		expect(config.rank(RankSlug("constructor"))).toBeUndefined();
		expect(config.platformFamily(PlatformFamilySlug(ALL_PLATFORM_FAMILIES))).toBeUndefined();
	});

	it("keeps the entity and when it was fetched", () => {
		expect(config.fetchedAt.toISOString()).toBe("2026-12-02T17:17:53.000Z");
		expect(SiegeConfig.from(config.data).fetchedAt).toBeInstanceOf(Date);
	});
});
