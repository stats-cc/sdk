import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it, vi } from "vitest";
import { APITimeoutError, APIUserAbortError, StatsCC, VERSION } from "../src/index.js";
import { json, mockFetch } from "./helpers.js";

const PROFILE = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92";

afterEach(() => {
	vi.unstubAllEnvs();
	vi.unstubAllGlobals();
});

describe("StatsCC", () => {
	it("keeps VERSION equal to package.json", () => {
		const pkg = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8")) as {
			version: string;
		};
		expect(VERSION).toBe(pkg.version);
	});

	it("reads the key and base URL from the environment", async () => {
		vi.stubEnv("STATSCC_API_KEY", "scc_env");
		vi.stubEnv("STATSCC_BASE_URL", "http://localhost:17000/");
		const { fetch, requests } = mockFetch(() => json({}));
		await new StatsCC(undefined, { fetch }).config.get();
		expect(requests[0]?.url.toString()).toBe("http://localhost:17000/v2/config");
		expect(requests[0]?.headers.get("x-api-key")).toBe("scc_env");
	});

	it("sends the key passed as the first argument over the environment's", async () => {
		vi.stubEnv("STATSCC_API_KEY", "scc_env");
		const { fetch, requests } = mockFetch(() => json({}));
		await new StatsCC("scc_pub_test", { fetch }).config.get();
		expect(requests[0]?.headers.get("x-api-key")).toBe("scc_pub_test");
	});

	it("sends no key when the key is null, whatever the environment says", async () => {
		vi.stubEnv("STATSCC_API_KEY", "scc_env");
		const { fetch, requests } = mockFetch(() => json({}));
		await new StatsCC(null, { fetch }).config.get();
		expect(requests[0]?.headers.has("x-api-key")).toBe(false);
	});

	it("uses the global fetch when none is passed", async () => {
		const { fetch, requests } = mockFetch(() => json({}));
		vi.stubGlobal("fetch", fetch);
		await new StatsCC("scc_test").config.get();
		expect(requests).toHaveLength(1);
	});

	it("merges client, resource and request headers, later ones winning", async () => {
		const { fetch, requests } = mockFetch(() => json({}));
		const client = new StatsCC("scc_test", { fetch, headers: { "X-Team": "a", "x-locale": "de" } });
		await client.config.get({ locale: "fr" }, { headers: { "x-team": "b" } });
		const headers = requests[0]?.headers;
		expect(headers?.get("x-team")).toBe("b");
		expect(headers?.get("x-locale")).toBe("fr");
		expect(headers?.get("accept")).toBe("application/json");
		expect(headers?.get("user-agent")).toBe(`stats-cc-sdk-typescript/${VERSION}`);
	});

	it("sends no user-agent from a browser", async () => {
		vi.stubGlobal("window", { document: {} });
		const { fetch, requests } = mockFetch(() => json({}));
		await new StatsCC(undefined, { fetch }).config.get();
		expect(requests[0]?.headers.has("user-agent")).toBe(false);
	});

	it("exposes request id, rate limit and quota of the last response", async () => {
		const { fetch } = mockFetch(() =>
			json(
				{},
				{
					headers: {
						"x-request-id": "req_01jcq7w8zk5m3n4p6r8t0v2x4z",
						"ratelimit-limit": "50",
						"ratelimit-remaining": "49",
						"ratelimit-reset": "1",
						"x-quota-limit": "50000",
						"x-quota-remaining": "41234",
						"x-quota-reset": "1767225600",
					},
				},
			),
		);
		const client = new StatsCC("scc_test", { fetch });
		expect(client.lastResponse).toBeNull();
		await client.profiles.get(PROFILE);
		expect(client.lastResponse).toMatchObject({
			status: 200,
			requestId: "req_01jcq7w8zk5m3n4p6r8t0v2x4z",
			rateLimit: { limit: 50, remaining: 49, reset: 1 },
			quota: { limit: 50000, remaining: 41234, resetAt: new Date("2026-01-01T00:00:00Z") },
		});
	});

	it("reports null rate limit and quota when the headers are absent", async () => {
		const { fetch } = mockFetch(() => json({}));
		const client = new StatsCC(undefined, { fetch });
		const { response } = await client.config.get().withResponse();
		expect(response.rateLimit).toBeNull();
		expect(response.quota).toBeNull();
		expect(response.requestId).toBeNull();
	});

	it("gives body and response metadata from withResponse", async () => {
		const { fetch } = mockFetch(() =>
			json({ id: PROFILE }, { headers: { "x-request-id": "req_01jcq7w8zk5m3n4p6r8t0v2x4y" } }),
		);
		const client = new StatsCC(undefined, { fetch });
		const { data, response } = await client.profiles.get(PROFILE).withResponse();
		expect(data).toEqual({ id: PROFILE });
		expect(response.requestId).toBe("req_01jcq7w8zk5m3n4p6r8t0v2x4y");
		expect(response.headers.get("content-type")).toBe("application/json");
	});

	it("passes an aborted signal through as APIUserAbortError", async () => {
		const { fetch } = mockFetch(
			(request) =>
				new Promise((_, reject) => {
					request.signal?.addEventListener("abort", () => reject(request.signal?.reason));
				}),
		);
		const controller = new AbortController();
		const pending = new StatsCC(undefined, { fetch }).config.get({}, { signal: controller.signal });
		controller.abort();
		await expect(pending).rejects.toBeInstanceOf(APIUserAbortError);
	});

	it("times out a hanging request", async () => {
		const { fetch, requests } = mockFetch(
			(request) =>
				new Promise((_, reject) => {
					request.signal?.addEventListener("abort", () => reject(request.signal?.reason));
				}),
		);
		const pending = new StatsCC(undefined, { fetch, maxRetries: 0 }).config.get({}, { timeout: 20 });
		await expect(pending).rejects.toBeInstanceOf(APITimeoutError);
		expect(requests).toHaveLength(1);
	});

	it("binds the global fetch, so runtimes that need `this` work", async () => {
		const calls: unknown[] = [];
		vi.stubGlobal("fetch", function (this: unknown) {
			calls.push(this);
			return Promise.resolve(json({}));
		});
		await new StatsCC().config.get();
		expect(calls[0]).toBe(globalThis);
	});
});
