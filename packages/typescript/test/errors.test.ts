import { describe, expect, it } from "vitest";
import {
	APIConnectionError,
	APIError,
	AuthenticationError,
	BadRequestError,
	ConflictError,
	InternalServerError,
	MissingScopeError,
	NotFoundError,
	PermissionDeniedError,
	QuotaExceededError,
	RateLimitError,
	StatsCC,
	StatsCCError,
	ValidationError,
} from "../src/index.js";
import { apiError, json, mockFetch, REQUEST_ID } from "./helpers.js";

async function failWith(response: Response): Promise<unknown> {
	const { fetch } = mockFetch(() => response);
	return new StatsCC({ apiKey: "scc_test", fetch, maxRetries: 0 }).config.get().catch((error: unknown) => error);
}

describe("errors", () => {
	it.each([
		[400, "malformed_body", BadRequestError],
		[400, "validation_failure", ValidationError],
		[401, "unauthorized", AuthenticationError],
		[403, "missing_scope", MissingScopeError],
		[403, "application_revoked", PermissionDeniedError],
		[403, "profile_not_allowed", PermissionDeniedError],
		[404, "unknown_profile", NotFoundError],
		[409, "subscription_limit_reached", ConflictError],
		[413, "payload_too_large", APIError],
		[429, "rate_limited", RateLimitError],
		[429, "quota_exceeded", QuotaExceededError],
		[500, "internal", InternalServerError],
		[503, "overloaded", InternalServerError],
	])("maps %i %s to %o", async (status, kind, type) => {
		const error = await failWith(apiError(status, kind));
		expect(error).toBeInstanceOf(type);
		expect(error).toBeInstanceOf(APIError);
		expect(error).toBeInstanceOf(StatsCCError);
		expect(error).toMatchObject({ status, kind, message: `${kind} message`, requestId: REQUEST_ID });
		expect((error as Error).name).toBe(type.name);
	});

	it("keeps quota exceeded and rate limited apart", async () => {
		const quota = await failWith(apiError(429, "quota_exceeded"));
		expect(quota).not.toBeInstanceOf(RateLimitError);
	});

	it("reads Retry-After on quota exceeded", async () => {
		const quota = await failWith(apiError(429, "quota_exceeded", { "retry-after": "3600" }));
		expect((quota as QuotaExceededError).retryAfter).toBe(3600);
	});

	it("maps an unknown webhook endpoint to NotFoundError", async () => {
		const error = await failWith(apiError(404, "unknown_webhook"));
		expect(error).toBeInstanceOf(NotFoundError);
		expect((error as NotFoundError).kind).toBe("unknown_webhook");
	});

	it("carries validation issues", async () => {
		const issues = [
			{ kind: "too_large", message: "Value must be less than or equal to 100", path: ["query", "limit"] },
		];
		const error = await failWith(apiError(400, "validation_failure", {}, { issues }));
		expect((error as ValidationError).issues).toEqual(issues);
	});

	it("carries the invalid_id issue of a webhook id in another form", async () => {
		const { fetch, requests } = mockFetch(() =>
			apiError(
				400,
				"validation_failure",
				{},
				{
					issues: [
						{
							path: ["path", "webhook_id"],
							kind: "invalid_id",
							message: "Value must be wh_ followed by a 26-character ULID",
						},
					],
				},
			),
		);
		const client = new StatsCC({ apiKey: "scc_test", fetch, maxRetries: 0 });
		const error = await client.webhooks.profiles
			.list("0193a1f2-0000-7000-8000-000000000001")
			.catch((e: unknown) => e);
		expect(requests).toHaveLength(1);
		expect(error).toBeInstanceOf(ValidationError);
		expect((error as ValidationError).issues.map((issue) => issue.kind)).toEqual(["invalid_id"]);
	});

	it("falls back to the x-request-id header when the body has none", async () => {
		const error = await failWith(
			json(
				{ kind: "unknown_profile", message: "Profile not found" },
				{ status: 404, headers: { "x-request-id": "req_01JCQ7W8ZK5M3N4P6R8T0V2X4Y" } },
			),
		);
		expect((error as APIError).requestId).toBe("req_01JCQ7W8ZK5M3N4P6R8T0V2X4Y");
	});

	it("carries rate-limit, quota and retry-after state", async () => {
		const error = await failWith(
			apiError(429, "rate_limited", {
				"retry-after": "3",
				"ratelimit-limit": "10",
				"ratelimit-remaining": "0",
				"ratelimit-reset": "3",
				"x-quota-limit": "250",
				"x-quota-remaining": "100",
				"x-quota-reset": "1767225600",
			}),
		);
		expect(error).toMatchObject({
			retryAfter: 3,
			rateLimit: { limit: 10, remaining: 0, reset: 3 },
			quota: { limit: 250, remaining: 100 },
		});
	});

	it("survives a body that is not the API's shape", async () => {
		const error = await failWith(
			new Response("Bad Gateway", { status: 502, headers: { "content-type": "text/html" } }),
		);
		expect(error).toBeInstanceOf(InternalServerError);
		expect(error).toMatchObject({ status: 502, kind: "internal", message: "Bad Gateway", body: "Bad Gateway" });
	});

	it("survives an empty error body", async () => {
		const error = await failWith(new Response(null, { status: 401 }));
		expect(error).toMatchObject({ status: 401, kind: "unauthorized", message: "Request failed with status 401" });
	});

	it("wraps a network failure as APIConnectionError with its cause", async () => {
		const cause = new TypeError("fetch failed");
		const fetch = () => Promise.reject(cause);
		const error = await new StatsCC({ fetch, maxRetries: 0 }).config.get().catch((e: unknown) => e);
		expect(error).toBeInstanceOf(APIConnectionError);
		expect((error as Error).cause).toBe(cause);
	});
});
