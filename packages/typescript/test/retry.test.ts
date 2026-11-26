import { afterEach, describe, expect, it, vi } from "vitest";
import {
	APIConnectionError,
	APIUserAbortError,
	InternalServerError,
	NotFoundError,
	QuotaExceededError,
	RateLimitError,
	StatsCC,
	type ClientOptions,
} from "../src/index.js";
import { parseRetryAfterSeconds } from "../src/core/errors.js";
import { isRetryableStatus, retryDelayMs } from "../src/core/retry.js";
import { apiError, json, mockFetch } from "./helpers.js";

afterEach(() => {
	vi.useRealTimers();
});

const failingFetch = () => Promise.reject(new TypeError("fetch failed"));

function client(responses: Response[], options: ClientOptions = {}) {
	const mock = mockFetch(responses);
	return { client: new StatsCC("scc_test", { fetch: mock.fetch, ...options }), requests: mock.requests };
}

describe("retries", () => {
	it("retries a 429 after Retry-After and returns the success", async () => {
		const { client: c, requests } = client([
			apiError(429, "rate_limited", { "retry-after": "0" }),
			json({ ok: 1 }),
		]);
		await expect(c.config.get()).resolves.toEqual({ ok: 1 });
		expect(requests).toHaveLength(2);
	});

	it("retries 5xx responses up to maxRetries, then throws the last error", async () => {
		const { client: c, requests } = client(
			[
				apiError(503, "overloaded", { "retry-after": "0" }),
				apiError(500, "internal", { "retry-after": "0" }),
				apiError(502, "internal", { "retry-after": "0" }),
			],
			{ maxRetries: 2 },
		);
		await expect(c.config.get()).rejects.toBeInstanceOf(InternalServerError);
		expect(requests).toHaveLength(3);
	});

	it("honors a per-request maxRetries", async () => {
		const { client: c, requests } = client([apiError(503, "overloaded", { "retry-after": "0" }), json({})]);
		await expect(c.config.get({}, { maxRetries: 0 })).rejects.toBeInstanceOf(InternalServerError);
		expect(requests).toHaveLength(1);
	});

	it("never retries quota_exceeded", async () => {
		const { client: c, requests } = client([apiError(429, "quota_exceeded", { "retry-after": "1" }), json({})]);
		await expect(c.config.get()).rejects.toBeInstanceOf(QuotaExceededError);
		expect(requests).toHaveLength(1);
	});

	it("never retries a 4xx other than 429", async () => {
		const { client: c, requests } = client([apiError(404, "unknown_profile"), json({})]);
		await expect(c.config.get()).rejects.toBeInstanceOf(NotFoundError);
		expect(requests).toHaveLength(1);
	});

	it("throws at once when Retry-After is longer than maxRetryDelay", async () => {
		const { client: c, requests } = client([apiError(429, "rate_limited", { "retry-after": "120" }), json({})], {
			maxRetryDelay: 60_000,
		});
		const error = await c.config.get().catch((e: unknown) => e);
		expect(error).toBeInstanceOf(RateLimitError);
		expect((error as RateLimitError).retryAfter).toBe(120);
		expect(requests).toHaveLength(1);
	});

	it("waits Retry-After before retrying", async () => {
		vi.useFakeTimers();
		const { client: c, requests } = client([
			apiError(429, "rate_limited", { "retry-after": "2" }),
			json({ ok: 1 }),
		]);
		const pending = c.config.get();
		await vi.advanceTimersByTimeAsync(1_999);
		expect(requests).toHaveLength(1);
		await vi.advanceTimersByTimeAsync(1);
		await expect(pending).resolves.toEqual({ ok: 1 });
		expect(requests).toHaveLength(2);
	});

	it("backs off exponentially without Retry-After", async () => {
		vi.useFakeTimers();
		vi.spyOn(Math, "random").mockReturnValue(0);
		const { client: c, requests } = client(
			[apiError(500, "internal"), apiError(500, "internal"), json({ ok: 1 })],
			{ maxRetries: 2 },
		);
		const pending = c.config.get();
		await vi.advanceTimersByTimeAsync(499);
		expect(requests).toHaveLength(1);
		await vi.advanceTimersByTimeAsync(1);
		expect(requests).toHaveLength(2);
		await vi.advanceTimersByTimeAsync(999);
		expect(requests).toHaveLength(2);
		await vi.advanceTimersByTimeAsync(1);
		await expect(pending).resolves.toEqual({ ok: 1 });
	});

	it("retries a connection failure", async () => {
		vi.useFakeTimers();
		let calls = 0;
		const fetch = () =>
			calls++ === 0 ? Promise.reject(new TypeError("fetch failed")) : Promise.resolve(json({ ok: 1 }));
		const pending = new StatsCC(undefined, { fetch }).config.get();
		await vi.advanceTimersByTimeAsync(500);
		await expect(pending).resolves.toEqual({ ok: 1 });
		expect(calls).toBe(2);
	});

	it("retries an attempt that timed out, with a fresh timeout", async () => {
		vi.useFakeTimers();
		vi.spyOn(Math, "random").mockReturnValue(0);
		let calls = 0;
		const fetch = (_input: RequestInfo | URL, init?: RequestInit) =>
			calls++ === 0
				? new Promise<Response>((_resolve, reject) => {
						init?.signal?.addEventListener("abort", () => reject(init.signal?.reason));
					})
				: Promise.resolve(json({ ok: 1 }));
		const pending = new StatsCC(undefined, { fetch, timeout: 1_000 }).config.get();
		await vi.advanceTimersByTimeAsync(1_000);
		expect(calls).toBe(1);
		await vi.advanceTimersByTimeAsync(500);
		await expect(pending).resolves.toEqual({ ok: 1 });
		expect(calls).toBe(2);
	});

	it("throws APIConnectionError once connection retries run out", async () => {
		await expect(
			new StatsCC(undefined, { fetch: failingFetch, maxRetries: 0 }).config.get(),
		).rejects.toBeInstanceOf(APIConnectionError);
	});

	it("stops waiting for a retry when the signal aborts", async () => {
		const { client: c, requests } = client([apiError(429, "rate_limited", { "retry-after": "30" }), json({})]);
		const controller = new AbortController();
		const pending = c.config.get({}, { signal: controller.signal });
		await vi.waitFor(() => expect(requests).toHaveLength(1));
		controller.abort();
		await expect(pending).rejects.toBeInstanceOf(APIUserAbortError);
		expect(requests).toHaveLength(1);
	});

	it("updates lastResponse on every attempt", async () => {
		const { client: c } = client([
			apiError(503, "overloaded", { "retry-after": "0", "x-request-id": "first" }),
			json({}, { headers: { "x-request-id": "second" } }),
		]);
		await c.config.get();
		expect(c.lastResponse?.requestId).toBe("second");
	});
});

describe("retry rules", () => {
	it("classifies statuses", () => {
		expect(isRetryableStatus(429, "rate_limited")).toBe(true);
		expect(isRetryableStatus(429, "quota_exceeded")).toBe(false);
		expect(isRetryableStatus(500, null)).toBe(true);
		expect(isRetryableStatus(503, "overloaded")).toBe(true);
		expect(isRetryableStatus(503, "timeout")).toBe(true);
		expect(isRetryableStatus(404, "unknown_profile")).toBe(false);
		expect(isRetryableStatus(409, "profile_update_too_soon")).toBe(false);
	});

	it("parses Retry-After as seconds or as an HTTP date", () => {
		const now = Date.parse("2026-11-12T20:00:00Z");
		expect(parseRetryAfterSeconds(new Headers({ "retry-after": "7" }), now)).toBe(7);
		expect(parseRetryAfterSeconds(new Headers({ "retry-after": "Thu, 12 Nov 2026 20:00:05 GMT" }), now)).toBe(5);
		expect(parseRetryAfterSeconds(new Headers({ "retry-after": "Thu, 12 Nov 2026 19:00:00 GMT" }), now)).toBe(0);
		expect(parseRetryAfterSeconds(new Headers({ "retry-after": "soon" }), now)).toBeNull();
		expect(parseRetryAfterSeconds(new Headers(), now)).toBeNull();
	});

	it("caps backoff at 8 seconds and jitters down by at most a quarter", () => {
		expect(retryDelayMs(1, null, () => 0)).toBe(500);
		expect(retryDelayMs(2, null, () => 0)).toBe(1_000);
		expect(retryDelayMs(10, null, () => 0)).toBe(8_000);
		expect(retryDelayMs(1, null, () => 1)).toBe(375);
		expect(retryDelayMs(1, new Headers({ "retry-after": "4" }), () => 0)).toBe(4_000);
	});
});
