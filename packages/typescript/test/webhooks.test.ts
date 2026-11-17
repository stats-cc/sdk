import { createHmac, randomBytes } from "node:crypto";
import { describe, expect, it } from "vitest";
import { StatsCC, verifyWebhook, WebhookVerificationError, type WebhookEvent } from "../src/index.js";

const NOW = Date.parse("2026-11-12T20:14:03Z");
const TIMESTAMP = String(NOW / 1000);
const ID = "evt_01jcq7w8zk5m3n4p6r8t0v2x4z";

function newSecret(): string {
	return `whsec_${randomBytes(24).toString("base64")}`;
}

/** Signs as Standard Webhooks specifies, with node:crypto rather than the SDK's own code. */
function signature(secret: string, id: string, timestamp: string, body: string): string {
	const key = Buffer.from(secret.replace(/^whsec_/, ""), "base64");
	return `v1,${createHmac("sha256", key).update(`${id}.${timestamp}.${body}`).digest("base64")}`;
}

const MATCH_EVENT = {
	id: ID,
	type: "match.completed",
	created_at: "2026-11-12T20:14:03Z",
	data: {
		match_id: "7d1faf77-1b21-4ad3-b6df-3368e087a9f4",
		season: "system-override",
		mode: "ranked-bomb",
		map: "club-house",
		started_at: "2026-11-12T19:40:00Z",
		ended_at: "2026-11-12T20:13:00Z",
		scores: [4, 2],
		profiles: [
			{
				profile_id: "f67508fb-fd32-414e-8c8c-e1dff7b2eb92",
				team: 0,
				result: "win",
				kills: 9,
				deaths: 4,
				rank_points_change: 24,
			},
		],
	},
} satisfies WebhookEvent;

const BODY = JSON.stringify(MATCH_EVENT);

function headers(secret: string | string[], overrides: Record<string, string> = {}) {
	const secrets = typeof secret === "string" ? [secret] : secret;
	return {
		"webhook-id": ID,
		"webhook-timestamp": TIMESTAMP,
		"webhook-signature": secrets.map((s) => signature(s, ID, TIMESTAMP, BODY)).join(" "),
		"content-type": "application/json",
		...overrides,
	};
}

describe("verifyWebhook", () => {
	it("returns the typed event for a valid request", async () => {
		const secret = newSecret();
		const event = await verifyWebhook({ payload: BODY, headers: headers(secret), secret, now: NOW });
		expect(event).toEqual(MATCH_EVENT);
		expect(event.type === "match.completed" && event.data.profiles[0]?.rank_points_change).toBe(24);
	});

	it("passes the Standard Webhooks reference vector", async () => {
		const payload = '{"test": 2432232314}';
		await expect(
			verifyWebhook({
				payload,
				headers: {
					"webhook-id": "msg_p5jXN8AQM9LWM0D4loKWxJek",
					"webhook-timestamp": "1614265330",
					"webhook-signature": "v1,g0hM9SsE+OTPJTGt/tmIKtSyZlE3uFJELVlNIOLJ1OE=",
				},
				secret: "whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw",
				now: 1614265330 * 1000,
			}),
		).resolves.toEqual({ test: 2432232314 });
	});

	it("accepts any of several signatures, as sent during a secret roll", async () => {
		const previous = newSecret();
		const current = newSecret();
		const both = headers([previous, current]);
		await expect(verifyWebhook({ payload: BODY, headers: both, secret: previous, now: NOW })).resolves.toEqual(
			MATCH_EVENT,
		);
		await expect(verifyWebhook({ payload: BODY, headers: both, secret: current, now: NOW })).resolves.toEqual(
			MATCH_EVENT,
		);
	});

	it("accepts several secrets on the receiving side", async () => {
		const current = newSecret();
		await expect(
			verifyWebhook({ payload: BODY, headers: headers(current), secret: [newSecret(), current], now: NOW }),
		).resolves.toEqual(MATCH_EVENT);
	});

	it("ignores signature versions it does not know", async () => {
		const secret = newSecret();
		const header = `v2,AAAA ${signature(secret, ID, TIMESTAMP, BODY)}`;
		await expect(
			verifyWebhook({
				payload: BODY,
				headers: headers(secret, { "webhook-signature": header }),
				secret,
				now: NOW,
			}),
		).resolves.toEqual(MATCH_EVENT);
	});

	it("accepts a secret without the whsec_ prefix", async () => {
		const secret = newSecret();
		await expect(
			verifyWebhook({ payload: BODY, headers: headers(secret), secret: secret.slice(6), now: NOW }),
		).resolves.toEqual(MATCH_EVENT);
	});

	it.each([
		["a Uint8Array", (body: string) => new TextEncoder().encode(body)],
		["an ArrayBuffer", (body: string) => new TextEncoder().encode(body).buffer],
		["a Node Buffer", (body: string) => Buffer.from(body)],
	])("takes the body as %s", async (_, encode) => {
		const secret = newSecret();
		await expect(
			verifyWebhook({ payload: encode(BODY), headers: headers(secret), secret, now: NOW }),
		).resolves.toEqual(MATCH_EVENT);
	});

	it("takes a Headers object, and header names in any case", async () => {
		const secret = newSecret();
		const upper = Object.fromEntries(Object.entries(headers(secret)).map(([k, v]) => [k.toUpperCase(), v]));
		await expect(verifyWebhook({ payload: BODY, headers: upper, secret, now: NOW })).resolves.toEqual(MATCH_EVENT);
		await expect(
			verifyWebhook({ payload: BODY, headers: new Headers(headers(secret)), secret, now: NOW }),
		).resolves.toEqual(MATCH_EVENT);
	});

	it.each([
		["a tampered body", (s: string) => ({ payload: BODY.replace('"kills":9', '"kills":90'), headers: headers(s) })],
		["the wrong secret", () => ({ payload: BODY, headers: headers(newSecret()) })],
		[
			"a changed id",
			(s: string) => ({ payload: BODY, headers: headers(s, { "webhook-id": "evt_01jcq7w8zk5m3n4p6r8t0v2x4y" }) }),
		],
		["a missing signature", (s: string) => ({ payload: BODY, headers: headers(s, { "webhook-signature": "" }) })],
		[
			"a malformed signature",
			(s: string) => ({ payload: BODY, headers: headers(s, { "webhook-signature": "v1" }) }),
		],
	])("rejects %s", async (_, build) => {
		const secret = newSecret();
		await expect(verifyWebhook({ ...build(secret), secret, now: NOW })).rejects.toBeInstanceOf(
			WebhookVerificationError,
		);
	});

	it("rejects a missing header", async () => {
		const secret = newSecret();
		const { "webhook-timestamp": _, ...rest } = headers(secret);
		await expect(verifyWebhook({ payload: BODY, headers: rest, secret, now: NOW })).rejects.toThrow(
			/Missing webhook-id/,
		);
	});

	it("enforces the timestamp tolerance in both directions", async () => {
		const secret = newSecret();
		const request = { payload: BODY, headers: headers(secret), secret };
		await expect(verifyWebhook({ ...request, now: NOW + 300_000 })).resolves.toEqual(MATCH_EVENT);
		await expect(verifyWebhook({ ...request, now: NOW + 301_000 })).rejects.toThrow(/too old/);
		await expect(verifyWebhook({ ...request, now: NOW - 301_000 })).rejects.toThrow(/in the future/);
		await expect(verifyWebhook({ ...request, now: NOW + 600_000, tolerance: 900 })).resolves.toEqual(MATCH_EVENT);
	});

	it("rejects a timestamp that is not Unix seconds", async () => {
		const secret = newSecret();
		const bad = headers(secret, { "webhook-timestamp": "2026-11-12T20:14:03Z" });
		await expect(verifyWebhook({ payload: BODY, headers: bad, secret, now: NOW })).rejects.toThrow(
			/Unix timestamp/,
		);
	});

	it("rejects a body that is not JSON once the signature matches", async () => {
		const secret = newSecret();
		const body = "not json";
		const signed = { ...headers(secret), "webhook-signature": signature(secret, ID, TIMESTAMP, body) };
		await expect(verifyWebhook({ payload: body, headers: signed, secret, now: NOW })).rejects.toThrow(/not JSON/);
	});

	it("refuses a parsed object in place of the raw body", async () => {
		const secret = newSecret();
		await expect(
			verifyWebhook({ payload: MATCH_EVENT as unknown as string, headers: headers(secret), secret, now: NOW }),
		).rejects.toThrow(TypeError);
	});

	it("refuses a secret that is not base64, and an empty secret list", async () => {
		await expect(
			verifyWebhook({ payload: BODY, headers: headers(newSecret()), secret: "whsec_!!!", now: NOW }),
		).rejects.toThrow(TypeError);
		await expect(
			verifyWebhook({ payload: BODY, headers: headers(newSecret()), secret: [], now: NOW }),
		).rejects.toThrow(TypeError);
	});

	it("is reachable from the client without an API key", async () => {
		const secret = newSecret();
		const client = new StatsCC({ apiKey: null, fetch: () => Promise.reject(new Error("no requests")) });
		const event = await client.webhooks.verify({ payload: BODY, headers: headers(secret), secret, now: NOW });
		expect(event.type).toBe("match.completed");
	});

	it("narrows profile.updated events", async () => {
		const secret = newSecret();
		const body = JSON.stringify({
			id: ID,
			type: "profile.updated",
			created_at: "2026-11-12T20:14:03Z",
			data: {
				profile_id: "f67508fb-fd32-414e-8c8c-e1dff7b2eb92",
				username: "Beaulo",
				platform: "pc",
				level: 312,
				ranks: [{ playlist: "ranked", rank: "champion", rank_points: 5200 }],
				updated_at: "2026-11-12T20:14:00Z",
			},
		});
		const signed = { ...headers(secret), "webhook-signature": signature(secret, ID, TIMESTAMP, body) };
		const event = await verifyWebhook({ payload: body, headers: signed, secret, now: NOW });
		expect(event.type === "profile.updated" && event.data.ranks[0]?.rank).toBe("champion");
	});

	it("returns an event of a type it does not know rather than refusing it", async () => {
		const secret = newSecret();
		const unknown = { id: ID, type: "profile.renamed", created_at: "2026-11-12T20:14:03Z", data: { a: 1 } };
		const body = JSON.stringify(unknown);
		const signed = { ...headers(secret), "webhook-signature": signature(secret, ID, TIMESTAMP, body) };
		await expect(verifyWebhook({ payload: body, headers: signed, secret, now: NOW })).resolves.toEqual(unknown);
	});
});
