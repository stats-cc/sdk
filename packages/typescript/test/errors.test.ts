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
import { documentBody, documentResponse } from "./document.js";
import { fixture, fixtureResponse, json, recordingFetch } from "./helpers.js";

async function failWith(response: Response): Promise<unknown> {
	const { fetch } = recordingFetch(() => response);
	return new StatsCC("scc_test", { fetch, maxRetries: 0 }).config.get().catch((error: unknown) => error);
}

describe("errors", () => {
	it.each([
		["get_profile", "400", ValidationError],
		["get_profile_summary", "400", BadRequestError],
		["get_profile", "401", AuthenticationError],
		["get_ban_timeline", "403", MissingScopeError],
		["get_profile", "403", PermissionDeniedError],
		["get_config_objects", "403", PermissionDeniedError],
		["batch_matches", "403", PermissionDeniedError],
		["get_profile", "404", NotFoundError],
		["remove_webhook_profiles", "404", NotFoundError],
		["update_profile", "409", ConflictError],
		["add_webhook_profiles", "409", ConflictError],
		["get_profile", "429", RateLimitError],
		["get_profile", "500", InternalServerError],
		["get_profile", "503", InternalServerError],
	])("maps the documented %s %s to its class", async (operationId, status, type) => {
		const body = documentBody(operationId, status) as { kind: string; message: string };
		const error = await failWith(documentResponse(operationId, status));
		expect(error).toBeInstanceOf(type);
		expect(error).toBeInstanceOf(APIError);
		expect(error).toBeInstanceOf(StatsCCError);
		expect(error).toMatchObject({ status: Number(status), kind: body.kind, message: body.message, body });
		expect((error as Error).name).toBe(type.name);
	});

	it("maps a status with no class of its own to a plain APIError", async () => {
		const error = await failWith(
			json({ kind: "payload_too_large", message: "Payload too large" }, { status: 413 }),
		);

		expect((error as Error).constructor).toBe(APIError);
		expect(error).toMatchObject({ status: 413, kind: "payload_too_large" });
	});

	it("reads the request id, rate limit and quota a failed response carries", async () => {
		const captured = fixture("unknown-profile");
		const error = await failWith(fixtureResponse("unknown-profile"));
		expect(error).toBeInstanceOf(NotFoundError);
		expect(error).toMatchObject({
			kind: "unknown_profile",
			requestId: captured.headers["x-request-id"],
			rateLimit: { limit: 2, remaining: 1, reset: 1 },
			quota: { limit: 250, remaining: 140, resetAt: new Date(1796169600 * 1000) },
		});
	});

	it("falls back to the x-request-id header when the body has none", async () => {
		const error = await failWith(
			json(documentBody("get_profile", "404"), {
				status: 404,
				headers: { "x-request-id": "req_01jcq7w8zk5m3n4p6r8t0v2x4y" },
			}),
		);

		expect((error as APIError).requestId).toBe("req_01jcq7w8zk5m3n4p6r8t0v2x4y");
	});

	it("reads Retry-After on rate limited and on quota exceeded", async () => {
		const rateLimited = await failWith(fixtureResponse("rate-limited"));
		expect(rateLimited).toBeInstanceOf(RateLimitError);
		expect(rateLimited).toMatchObject({ retryAfter: 1, rateLimit: { limit: 2, remaining: 0, reset: 1 } });
		const quota = await failWith(fixtureResponse("quota-exceeded"));
		expect(quota).toBeInstanceOf(QuotaExceededError);
		expect(quota).not.toBeInstanceOf(RateLimitError);
		expect(quota).toMatchObject({
			retryAfter: 4503,
			requestId: "req_01m8swgp01fxjh2dqfsk398p6r",
			quota: { limit: 250, remaining: 0 },
		});
	});

	it("carries each rejected parameter of a validation failure", async () => {
		const error = await failWith(fixtureResponse("validation-failure"));
		expect(error).toBeInstanceOf(ValidationError);
		expect((error as ValidationError).issues).toEqual([
			{
				path: ["query", "limit"],
				kind: "too_large",
				message: "Value is too large to be processed for this field",
			},
		]);
	});

	it("carries the invalid_id issue of a webhook id in another form", async () => {
		const { fetch, requests } = recordingFetch(() => documentResponse("list_webhook_profiles", "400"));
		const client = new StatsCC("scc_test", { fetch, maxRetries: 0 });
		const error = await client.webhooks.profiles
			.list("0193a1f2-0000-7000-8000-000000000001")
			.catch((caught: unknown) => caught);

		expect(requests).toHaveLength(1);
		expect(error).toBeInstanceOf(ValidationError);
		expect((error as ValidationError).issues.map((issue) => issue.kind)).toEqual(["invalid_id"]);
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
		const error = await new StatsCC("scc_test", { fetch, maxRetries: 0 }).config.get().catch((e: unknown) => e);
		expect(error).toBeInstanceOf(APIConnectionError);
		expect((error as Error).cause).toBe(cause);
	});

	it("never puts the API key in a message", async () => {
		const error = await failWith(fixtureResponse("unauthorized"));
		expect(error).toBeInstanceOf(AuthenticationError);
		expect(JSON.stringify({ message: (error as Error).message, body: (error as APIError).body })).not.toContain(
			"scc_test",
		);
	});
});
