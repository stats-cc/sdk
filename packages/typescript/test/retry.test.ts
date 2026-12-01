import { afterEach, describe, expect, it, vi } from "vitest";
import {
	APIConnectionError,
	APIError,
	APITimeoutError,
	APIUserAbortError,
	InternalServerError,
	NotFoundError,
	QuotaExceededError,
	RateLimitError,
	StatsCC,
	StatsCCError,
	type ClientOptions,
} from "../src/index.js";
import { parseRetryAfterSeconds } from "../src/core/response.js";
import { backoffMs, retryDelayMs } from "../src/core/retry.js";
import { documentBody, documentResponse } from "./document.js";
import { fixtureResponse, json, recordingFetch } from "./helpers.js";

/** The longest first backoff, before jitter takes up to a quarter off */
const FIRST_BACKOFF_MS = 500;

const POLICY = { maxRetries: 2, maxRetryDelay: 60_000 };

/** A fetch that never reaches the API, as with a DNS failure */
const unreachable = () => Promise.reject(new TypeError("fetch failed"));

afterEach(() => {
	vi.useRealTimers();
});

function client(responses: Response[], options: ClientOptions = {}) {
	const { fetch, requests } = recordingFetch(responses);
	return { client: new StatsCC("scc_test", { fetch, ...options }), requests };
}

/** A documented error response for `get_profile`, with extra headers such as `retry-after` */
function documented(status: string, headers: Record<string, string> = {}): Response {
	return json(documentBody("get_profile", status), { status: Number(status), headers });
}

function apiError(status: number, kind: string, headers: Record<string, string> = {}): APIError {
	return APIError.from({ status, headers: new Headers(headers), body: { kind }, rateLimit: null, quota: null });
}

describe("retryDelayMs", () => {
	it("retries a connection failure, a timeout, a 5xx and a 429 rate_limited with backoff", () => {
		for (const error of [
			new APIConnectionError("down"),
			new APITimeoutError("slow"),
			apiError(500, "internal"),
			apiError(503, "timeout"),
			apiError(429, "rate_limited"),
		]) {
			expect(
				retryDelayMs(error, 0, POLICY, () => 0),
				error.name,
			).toBe(FIRST_BACKOFF_MS);
		}
	});

	it("gives up on quota_exceeded, any other 4xx, an abort and an unreadable success", () => {
		for (const error of [
			apiError(429, "quota_exceeded", { "retry-after": "60" }),
			apiError(404, "unknown_profile"),
			apiError(409, "profile_update_too_soon"),
			new APIUserAbortError("aborted"),
			new StatsCCError("The API answered 200 with a body that is not JSON"),
		]) {
			expect(retryDelayMs(error, 0, POLICY), error.message).toBeNull();
		}
	});

	it("gives up once the retries are spent", () => {
		expect(retryDelayMs(apiError(500, "internal"), 1, POLICY, () => 0)).toBe(1_000);
		expect(retryDelayMs(apiError(500, "internal"), 2, POLICY)).toBeNull();
		expect(retryDelayMs(apiError(500, "internal"), 0, { ...POLICY, maxRetries: 0 })).toBeNull();
	});

	it("waits Retry-After when sent, and gives up when it is longer than maxRetryDelay", () => {
		expect(retryDelayMs(apiError(429, "rate_limited", { "retry-after": "4" }), 0, POLICY)).toBe(4_000);
		expect(retryDelayMs(apiError(503, "overloaded", { "retry-after": "0" }), 0, POLICY)).toBe(0);
		expect(retryDelayMs(apiError(429, "rate_limited", { "retry-after": "61" }), 0, POLICY)).toBeNull();
	});

	it("never holds the backoff to maxRetryDelay, which bounds only Retry-After", () => {
		expect(retryDelayMs(apiError(500, "internal"), 0, { maxRetries: 2, maxRetryDelay: 100 }, () => 0)).toBe(500);
	});
});

describe("backoffMs", () => {
	it("doubles from 0.5 s, caps at 8 s and jitters down by at most a quarter", () => {
		expect([1, 2, 3, 4, 5, 6, 10].map((retry) => backoffMs(retry, () => 0))).toEqual([
			500, 1_000, 2_000, 4_000, 8_000, 8_000, 8_000,
		]);

		expect(backoffMs(1, () => 1)).toBe(375);
	});
});

describe("parseRetryAfterSeconds", () => {
	it("reads seconds or an HTTP date, and nothing else", () => {
		const now = Date.parse("2026-11-12T20:00:00Z");
		expect(parseRetryAfterSeconds(new Headers({ "retry-after": "7" }), now)).toBe(7);
		expect(parseRetryAfterSeconds(new Headers({ "retry-after": "Thu, 12 Nov 2026 20:00:05 GMT" }), now)).toBe(5);
		expect(parseRetryAfterSeconds(new Headers({ "retry-after": "Thu, 12 Nov 2026 19:00:00 GMT" }), now)).toBe(0);
		expect(parseRetryAfterSeconds(new Headers({ "retry-after": "soon" }), now)).toBeNull();
		expect(parseRetryAfterSeconds(new Headers(), now)).toBeNull();
	});
});

describe("retries", () => {
	it("retries a 429 after Retry-After and returns the success", async () => {
		const { client: c, requests } = client([
			documented("429", { "retry-after": "0" }),
			documentResponse("get_config"),
		]);

		await expect(c.config.get()).resolves.toEqual(documentBody("get_config"));
		expect(requests).toHaveLength(2);
	});

	it("retries 5xx responses up to maxRetries, then throws the last error", async () => {
		const { client: c, requests } = client([
			documented("503", { "retry-after": "0" }),
			documented("500", { "retry-after": "0" }),
			documented("500", { "retry-after": "0" }),
		]);

		await expect(c.config.get()).rejects.toBeInstanceOf(InternalServerError);
		expect(requests).toHaveLength(3);
	});

	it("honors a per-request maxRetries", async () => {
		const { client: c, requests } = client([documented("503", { "retry-after": "0" }), json({})]);
		await expect(c.config.get({}, { maxRetries: 0 })).rejects.toBeInstanceOf(InternalServerError);
		expect(requests).toHaveLength(1);
	});

	it("never retries quota_exceeded or a 4xx other than 429", async () => {
		const quota = client([fixtureResponse("quota-exceeded"), json({})]);
		await expect(quota.client.config.get()).rejects.toBeInstanceOf(QuotaExceededError);
		expect(quota.requests).toHaveLength(1);
		const missing = client([documented("404"), json({})]);
		await expect(missing.client.config.get()).rejects.toBeInstanceOf(NotFoundError);
		expect(missing.requests).toHaveLength(1);
	});

	it("throws at once when Retry-After is longer than maxRetryDelay", async () => {
		const { client: c, requests } = client([documented("429", { "retry-after": "120" }), json({})]);
		const error = await c.config.get().catch((caught: unknown) => caught);
		expect(error).toBeInstanceOf(RateLimitError);
		expect((error as RateLimitError).retryAfter).toBe(120);
		expect(requests).toHaveLength(1);
	});

	it("waits out Retry-After before retrying", async () => {
		vi.useFakeTimers();
		const { client: c, requests } = client([fixtureResponse("rate-limited"), json({ ok: 1 })]);
		const pending = c.config.get();
		await vi.advanceTimersByTimeAsync(999);
		expect(requests).toHaveLength(1);
		await vi.advanceTimersByTimeAsync(1);
		await expect(pending).resolves.toEqual({ ok: 1 });
		expect(requests).toHaveLength(2);
	});

	it("backs off before retrying a connection failure", async () => {
		vi.useFakeTimers();
		let calls = 0;
		const fetch = () =>
			calls++ === 0 ? Promise.reject(new TypeError("fetch failed")) : Promise.resolve(json({ ok: 1 }));

		const pending = new StatsCC("scc_test", { fetch }).config.get();
		await vi.advanceTimersByTimeAsync(0);
		expect(calls).toBe(1);
		await vi.advanceTimersByTimeAsync(FIRST_BACKOFF_MS);
		await expect(pending).resolves.toEqual({ ok: 1 });
		expect(calls).toBe(2);
	});

	it("retries an attempt that timed out, with a fresh timeout", async () => {
		vi.useFakeTimers();
		let calls = 0;
		const fetch = (_input: RequestInfo | URL, init?: RequestInit) =>
			calls++ === 0
				? new Promise<Response>((_resolve, reject) => {
						init?.signal?.addEventListener("abort", () => reject(init.signal?.reason));
					})
				: Promise.resolve(json({ ok: 1 }));

		const pending = new StatsCC("scc_test", { fetch, timeout: 1_000 }).config.get();
		await vi.advanceTimersByTimeAsync(1_000);
		expect(calls).toBe(1);
		await vi.advanceTimersByTimeAsync(FIRST_BACKOFF_MS);
		await expect(pending).resolves.toEqual({ ok: 1 });
		expect(calls).toBe(2);
	});

	it("throws APIConnectionError once connection retries run out", async () => {
		await expect(
			new StatsCC("scc_test", { fetch: unreachable, maxRetries: 0 }).config.get(),
		).rejects.toBeInstanceOf(APIConnectionError);
	});

	it("stops waiting for a retry when the signal aborts", async () => {
		const { client: c, requests } = client([documented("429", { "retry-after": "30" }), json({})]);
		const controller = new AbortController();
		const pending = c.config.get({}, { signal: controller.signal });
		await vi.waitFor(() => expect(requests).toHaveLength(1));
		controller.abort();
		await expect(pending).rejects.toBeInstanceOf(APIUserAbortError);
		expect(requests).toHaveLength(1);
	});

	it("updates lastResponse on every attempt", async () => {
		const { client: c } = client([
			documented("503", { "retry-after": "0", "x-request-id": "req_01jcq7w8zk5m3n4p6r8t0v2x4a" }),
			json({}, { headers: { "x-request-id": "req_01jcq7w8zk5m3n4p6r8t0v2x4b" } }),
		]);

		await c.config.get();
		expect(c.lastResponse?.requestId).toBe("req_01jcq7w8zk5m3n4p6r8t0v2x4b");
	});
});
