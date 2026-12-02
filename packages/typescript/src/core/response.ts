import type { RequestId } from "../generated/siege.js";

/** The application's rate bucket, from the `RateLimit-*` headers */
export interface RateLimit {
	/** Requests a full bucket holds */
	limit: number;
	/** Requests left in the bucket */
	remaining: number;
	/** Seconds until the bucket is full again */
	reset: number;
}

/** The quota window closest to running out, from the `x-quota-*` headers */
export interface Quota {
	/** Requests the window allows */
	limit: number;
	/** Requests left in the window */
	remaining: number;
	/** When the window resets */
	resetAt: Date;
}

/** What a response said beyond its body */
export interface ResponseMeta {
	/** HTTP status */
	status: number;
	/** Response headers */
	headers: Headers;
	/** The `x-request-id` the API assigned, for support requests */
	requestId: RequestId | null;
	/** Rate-limit state, sent to requests made with an API key */
	rateLimit: RateLimit | null;
	/** Quota state, sent to requests made with an API key */
	quota: Quota | null;
}

/** A response body together with what the response said about it */
export interface APIResponse<T> {
	data: T;
	response: ResponseMeta;
}

/** Reads request id, rate-limit and quota state from response headers */
export function readResponseMeta(response: Response): ResponseMeta {
	const { headers } = response;
	return {
		status: response.status,
		headers,
		requestId: headers.get("x-request-id"),
		rateLimit: readRateLimit(headers),
		quota: readQuota(headers),
	};
}

/** Seconds from `Retry-After`, as a number of seconds or an HTTP date */
export function parseRetryAfterSeconds(headers: Headers, now: number = Date.now()): number | null {
	const value = headers.get("retry-after");
	if (value === null || value.trim() === "") return null;
	const seconds = Number(value);
	if (Number.isFinite(seconds)) return Math.max(0, seconds);
	const date = Date.parse(value);
	return Number.isNaN(date) ? null : Math.max(0, (date - now) / 1000);
}

function readRateLimit(headers: Headers): RateLimit | null {
	const limit = readNumber(headers, "ratelimit-limit");
	const remaining = readNumber(headers, "ratelimit-remaining");
	const reset = readNumber(headers, "ratelimit-reset");
	if (limit === null || remaining === null || reset === null) return null;
	return { limit, remaining, reset };
}

function readQuota(headers: Headers): Quota | null {
	const limit = readNumber(headers, "x-quota-limit");
	const remaining = readNumber(headers, "x-quota-remaining");
	const reset = readNumber(headers, "x-quota-reset");
	if (limit === null || remaining === null || reset === null) return null;
	return { limit, remaining, resetAt: new Date(reset * 1000) };
}

function readNumber(headers: Headers, name: string): number | null {
	const value = headers.get(name);
	if (value === null || value.trim() === "") return null;
	const number = Number(value);
	return Number.isFinite(number) ? number : null;
}
