import type { RequestId, ValidationIssue } from "../generated/siege.js";
import type { Quota, RateLimit } from "./response.js";

/**
 * Every `kind` the API documents. The API may add more, so a `kind` is any string and these are the ones worth
 * autocompleting.
 */
export type ErrorKind =
	| "application_revoked"
	| "hidden_profile"
	| "internal"
	| "invalid_date_range"
	| "ip_not_allowed"
	| "malformed_body"
	| "missing_scope"
	| "origin_not_allowed"
	| "overloaded"
	| "payload_too_large"
	| "profile_not_allowed"
	| "profile_update_too_soon"
	| "quota_exceeded"
	| "rate_limited"
	| "subscription_limit_reached"
	| "timeout"
	| "unauthorized"
	| "unknown_datacenter"
	| "unknown_item"
	| "unknown_leaderboard"
	| "unknown_map"
	| "unknown_match"
	| "unknown_mode"
	| "unknown_platform"
	| "unknown_playlist"
	| "unknown_profile"
	| "unknown_region"
	| "unknown_route"
	| "unknown_season"
	| "unknown_webhook"
	| "validation_failure"
	| (string & {});

/** Base class of everything the SDK throws. */
export class StatsCCError extends Error {
	override readonly name: string = "StatsCCError";
}

/** What the SDK knows about a failed response. */
export interface APIErrorInit {
	status: number;
	headers: Headers;
	body: unknown;
	rateLimit: RateLimit | null;
	quota: Quota | null;
}

/** The API answered with a status outside 2xx. */
export class APIError extends StatsCCError {
	override readonly name: string = "APIError";
	/** HTTP status. */
	readonly status: number;
	/** Stable machine-readable code to branch on, such as `unknown_profile`. */
	readonly kind: ErrorKind;
	/** The request id the API assigned, for support requests. */
	readonly requestId: RequestId | null;
	/** Response headers. */
	readonly headers: Headers;
	/** Parsed response body, or the raw text when it was not JSON. */
	readonly body: unknown;
	/** Rate-limit state the response disclosed. */
	readonly rateLimit: RateLimit | null;
	/** Quota state the response disclosed. */
	readonly quota: Quota | null;

	constructor(message: string, kind: ErrorKind, init: APIErrorInit) {
		super(message);
		this.status = init.status;
		this.kind = kind;
		this.headers = init.headers;
		this.body = init.body;
		this.rateLimit = init.rateLimit;
		this.quota = init.quota;
		this.requestId = readString(init.body, "request_id") ?? init.headers.get("x-request-id");
	}

	/** Builds the most specific error class for a failed response. */
	static from(init: APIErrorInit): APIError {
		const kind = readString(init.body, "kind") ?? fallbackKind(init.status);
		const message =
			readString(init.body, "message") ??
			(typeof init.body === "string" && init.body !== ""
				? init.body
				: `Request failed with status ${init.status}`);

		switch (init.status) {
			case 400:
				return kind === "validation_failure"
					? new ValidationError(message, kind, init)
					: new BadRequestError(message, kind, init);
			case 401:
				return new AuthenticationError(message, kind, init);
			case 403:
				return kind === "missing_scope"
					? new MissingScopeError(message, kind, init)
					: new PermissionDeniedError(message, kind, init);
			case 404:
				return new NotFoundError(message, kind, init);
			case 409:
				return new ConflictError(message, kind, init);
			case 429:
				return kind === "quota_exceeded"
					? new QuotaExceededError(message, kind, init)
					: new RateLimitError(message, kind, init);
			default:
				return init.status >= 500
					? new InternalServerError(message, kind, init)
					: new APIError(message, kind, init);
		}
	}
}

/** 400: the request was malformed. */
export class BadRequestError extends APIError {
	override readonly name: string = "BadRequestError";
}

/**
 * 400 `validation_failure`: one or more parameters were rejected, each listed in `issues` with its own `kind`, such as
 * `invalid_id` for a webhook id that is not `wh_` and a ULID.
 */
export class ValidationError extends BadRequestError {
	override readonly name: string = "ValidationError";
	/** Every rejected parameter, with the path that names it and why. */
	readonly issues: ValidationIssue[];

	constructor(message: string, kind: ErrorKind, init: APIErrorInit) {
		super(message, kind, init);
		const issues = isRecord(init.body) ? init.body["issues"] : undefined;
		this.issues = Array.isArray(issues) ? (issues as ValidationIssue[]) : [];
	}
}

/** 401: no credential the API accepts, such as a missing or unknown API key. */
export class AuthenticationError extends APIError {
	override readonly name: string = "AuthenticationError";
}

/**
 * 403: the key may not make this request, such as a revoked application or an address outside the allowlist.
 * `profile_not_allowed` is an application restricted to certain profiles reaching another, as a sandbox application
 * always is to its test profiles.
 */
export class PermissionDeniedError extends APIError {
	override readonly name: string = "PermissionDeniedError";
}

/** 403 `missing_scope`: the application lacks a scope the route needs. */
export class MissingScopeError extends PermissionDeniedError {
	override readonly name: string = "MissingScopeError";
}

/** 404: the profile, match, item, slug or webhook endpoint does not exist, such as `unknown_webhook`. `kind` says which. */
export class NotFoundError extends APIError {
	override readonly name: string = "NotFoundError";
}

/** 409: the request conflicts with current state: `profile_update_too_soon` or `subscription_limit_reached`. */
export class ConflictError extends APIError {
	override readonly name: string = "ConflictError";
}

/** 429 `rate_limited`: requests came faster than the application's rate. Thrown once retries run out. */
export class RateLimitError extends APIError {
	override readonly name: string = "RateLimitError";
	/** Seconds the API asked to wait, from `Retry-After`. */
	readonly retryAfter: number | null;

	constructor(message: string, kind: ErrorKind, init: APIErrorInit) {
		super(message, kind, init);
		this.retryAfter = parseRetryAfterSeconds(init.headers);
	}
}

/**
 * 429 `quota_exceeded`: the daily or monthly quota is spent. Never retried, since it lasts until the window resets,
 * `retryAfter` seconds from now.
 */
export class QuotaExceededError extends APIError {
	override readonly name: string = "QuotaExceededError";
	/** Seconds until the quota window resets, from `Retry-After`. */
	readonly retryAfter: number | null;

	constructor(message: string, kind: ErrorKind, init: APIErrorInit) {
		super(message, kind, init);
		this.retryAfter = parseRetryAfterSeconds(init.headers);
	}
}

/** 5xx: the API failed or shed the request. Thrown once retries run out. */
export class InternalServerError extends APIError {
	override readonly name: string = "InternalServerError";
}

/** The request never got a response, such as a DNS failure or a dropped connection. */
export class APIConnectionError extends StatsCCError {
	override readonly name: string = "APIConnectionError";
}

/** The request ran past its timeout. */
export class APITimeoutError extends APIConnectionError {
	override readonly name: string = "APITimeoutError";
}

/** The caller aborted the request through its `signal`. */
export class APIUserAbortError extends StatsCCError {
	override readonly name: string = "APIUserAbortError";
}

/** A webhook request failed verification: a missing header, a stale timestamp or no matching signature. */
export class WebhookVerificationError extends StatsCCError {
	override readonly name: string = "WebhookVerificationError";
}

/** Seconds from `Retry-After`, as a number of seconds or an HTTP date. */
export function parseRetryAfterSeconds(headers: Headers, now: number = Date.now()): number | null {
	const value = headers.get("retry-after");
	if (value === null || value.trim() === "") return null;
	const seconds = Number(value);
	if (Number.isFinite(seconds)) return Math.max(0, seconds);
	const date = Date.parse(value);
	return Number.isNaN(date) ? null : Math.max(0, (date - now) / 1000);
}

function fallbackKind(status: number): ErrorKind {
	if (status === 401) return "unauthorized";
	if (status === 429) return "rate_limited";
	if (status >= 500) return "internal";
	return "unknown";
}

function readString(body: unknown, key: string): string | null {
	if (!isRecord(body)) return null;
	const value = body[key];
	return typeof value === "string" ? value : null;
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === "object" && value !== null && !Array.isArray(value);
}
