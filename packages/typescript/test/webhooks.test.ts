import { randomBytes } from "node:crypto";
import { describe, expect, it } from "vitest";
import {
	StatsCC,
	StatsCCError,
	verifyWebhook,
	verifyWebhookSignature,
	WebhookVerificationError,
	type WebhookEvent,
} from "../src/index.js";
import { delivery, signature, webhookBody } from "./helpers.js";

const BODY = webhookBody("match-ended");
const EVENT = JSON.parse(BODY) as WebhookEvent;
const NOW = Date.parse(EVENT.created_at);
const TIMESTAMP = String(NOW / 1000);
const ID = EVENT.id;

function newSecret(): string {
	return `whsec_${randomBytes(24).toString("base64")}`;
}

/** The headers stats.cc sends with `body`, signed by every secret given */
function headers(secret: string | string[], overrides: Record<string, string> = {}, body = BODY) {
	const secrets = typeof secret === "string" ? [secret] : secret;
	return {
		"webhook-id": ID,
		"webhook-timestamp": TIMESTAMP,
		"webhook-signature": secrets.map((s) => signature(s, ID, TIMESTAMP, body)).join(" "),
		"content-type": "application/json",
		...overrides,
	};
}

describe("verifyWebhook", () => {
	it("returns the typed event for a valid request", async () => {
		const secret = newSecret();
		const event = await verifyWebhook({ payload: BODY, headers: headers(secret), secret, now: NOW });
		expect(event).toEqual(EVENT);
		expect(event.type === "match.ended" && event.data.profiles[0]?.rank_points_change).toBe(46);
	});

	it("reads the queue and rank each profile's game counted toward", async () => {
		const secret = newSecret();
		const body = webhookBody("match-ended-ranked-solo");
		const id = (JSON.parse(body) as WebhookEvent).id;
		const signed = {
			...headers(secret),
			"webhook-id": id,
			"webhook-signature": signature(secret, id, TIMESTAMP, body),
		};

		const event = await verifyWebhook({ payload: body, headers: signed, secret, now: NOW });
		expect(event).toEqual(JSON.parse(body));
		if (event.type !== "match.ended") throw new Error(`expected match.ended, got ${event.type}`);
		expect([event.data.mode, event.data.datacenter, event.data.end_reason]).toEqual([
			"ranked-bomb",
			"east-us",
			"finished",
		]);

		expect(
			event.data.profiles.map((profile) => [profile.mode, profile.playlist, profile.rank, profile.rank_points]),
		).toEqual([
			["ranked-solo-bomb", "ranked-solo", "v7-gold-ii", 2840],
			["ranked-bomb", "ranked", "v7-platinum-iv", 3175],
		]);
	});

	it("leaves the queue fields out of an event sent before they existed", async () => {
		const secret = newSecret();
		const event = await verifyWebhook({ payload: BODY, headers: headers(secret), secret, now: NOW });
		if (event.type !== "match.ended") throw new Error(`expected match.ended, got ${event.type}`);
		expect([event.data.datacenter, event.data.end_reason]).toEqual([undefined, undefined]);
		const profile = event.data.profiles[0];
		expect([profile?.mode, profile?.playlist, profile?.rank, profile?.rank_points]).toEqual([
			undefined,
			undefined,
			undefined,
			undefined,
		]);
	});

	it("narrows profile.updated events", async () => {
		const secret = newSecret();
		const body = webhookBody("profile-updated");
		const id = (JSON.parse(body) as WebhookEvent).id;
		const signed = {
			...headers(secret),
			"webhook-id": id,
			"webhook-signature": signature(secret, id, TIMESTAMP, body),
		};

		const event = await verifyWebhook({ payload: body, headers: signed, secret, now: NOW });
		expect(event.type === "profile.updated" && event.data.ranks.map((rank) => [rank.playlist, rank.rank])).toEqual([
			["ranked", "v7-champion-i"],
			["ranked-solo", "v7-diamond-iii"],
			["legend-division", "legend-division"],
		]);
	});

	it("passes the Standard Webhooks reference vector", async () => {
		const request = {
			payload: '{"test": 2432232314}',
			headers: {
				"webhook-id": "msg_p5jXN8AQM9LWM0D4loKWxJek",
				"webhook-timestamp": "1614265330",
				"webhook-signature": "v1,g0hM9SsE+OTPJTGt/tmIKtSyZlE3uFJELVlNIOLJ1OE=",
			},
			secret: "whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw",
			now: 1614265330 * 1000,
		};

		await expect(verifyWebhook(request)).resolves.toEqual({ test: 2432232314 });
	});

	it("accepts any of several signatures, as sent during a secret roll", async () => {
		const previous = newSecret();
		const current = newSecret();
		const both = headers([previous, current]);
		await expect(verifyWebhook({ payload: BODY, headers: both, secret: previous, now: NOW })).resolves.toEqual(
			EVENT,
		);

		await expect(verifyWebhook({ payload: BODY, headers: both, secret: current, now: NOW })).resolves.toEqual(
			EVENT,
		);
	});

	it("accepts several secrets on the receiving side", async () => {
		const current = newSecret();
		await expect(
			verifyWebhook({ payload: BODY, headers: headers(current), secret: [newSecret(), current], now: NOW }),
		).resolves.toEqual(EVENT);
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
		).resolves.toEqual(EVENT);
	});

	it("accepts a secret without the whsec_ prefix", async () => {
		const secret = newSecret();
		await expect(
			verifyWebhook({ payload: BODY, headers: headers(secret), secret: secret.slice(6), now: NOW }),
		).resolves.toEqual(EVENT);
	});

	it.each([
		["a Uint8Array", (body: string) => new TextEncoder().encode(body)],
		["an ArrayBuffer", (body: string) => new TextEncoder().encode(body).buffer],
		["a Node Buffer", (body: string) => Buffer.from(body)],
	])("takes the body as %s", async (_, encode) => {
		const secret = newSecret();
		await expect(
			verifyWebhook({ payload: encode(BODY), headers: headers(secret), secret, now: NOW }),
		).resolves.toEqual(EVENT);
	});

	it("takes a Headers object, and header names in any case", async () => {
		const secret = newSecret();
		const upper = Object.fromEntries(Object.entries(headers(secret)).map(([k, v]) => [k.toUpperCase(), v]));
		await expect(verifyWebhook({ payload: BODY, headers: upper, secret, now: NOW })).resolves.toEqual(EVENT);
		await expect(
			verifyWebhook({ payload: BODY, headers: new Headers(headers(secret)), secret, now: NOW }),
		).resolves.toEqual(EVENT);
	});

	it.each([
		[
			"a tampered body",
			(s: string) => ({ payload: BODY.replace('"kills": 3', '"kills": 30'), headers: headers(s) }),
		],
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
		await expect(verifyWebhook({ ...request, now: NOW + 300_000 })).resolves.toEqual(EVENT);
		await expect(verifyWebhook({ ...request, now: NOW + 301_000 })).rejects.toThrow(/too old/);
		await expect(verifyWebhook({ ...request, now: NOW - 301_000 })).rejects.toThrow(/in the future/);
		await expect(verifyWebhook({ ...request, now: NOW + 600_000, tolerance: 900 })).resolves.toEqual(EVENT);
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
		await expect(
			verifyWebhook({ payload: body, headers: headers(secret, {}, body), secret, now: NOW }),
		).rejects.toThrow(/not JSON/);
	});

	it("refuses a parsed object in place of the raw body, as untyped JavaScript could pass", async () => {
		const secret = newSecret();
		const parsed: unknown = EVENT;
		await expect(
			verifyWebhook({ payload: parsed as string, headers: headers(secret), secret, now: NOW }),
		).rejects.toThrow(StatsCCError);
	});

	it("refuses a malformed secret or none as a configuration error, before reading the request", async () => {
		for (const secret of ["whsec_...", "whsec_!!!", "whsec_", "", []]) {
			for (const sent of [headers(newSecret()), {}]) {
				const thrown: unknown = await verifyWebhook({ payload: BODY, headers: sent, secret, now: NOW }).catch(
					(error: unknown) => error,
				);

				expect(thrown).toBeInstanceOf(StatsCCError);
				expect(thrown).not.toBeInstanceOf(WebhookVerificationError);
			}
		}
	});

	it("accepts a secret without its whsec_ prefix", async () => {
		const secret = newSecret();
		await expect(
			verifyWebhook({ payload: BODY, headers: headers(secret), secret: secret.slice("whsec_".length), now: NOW }),
		).resolves.toEqual(EVENT);
	});

	it("returns an event of a type it does not know rather than refusing it", async () => {
		const secret = newSecret();
		const unknown = { id: ID, type: "profile.renamed", created_at: EVENT.created_at, data: { a: 1 } };
		const body = JSON.stringify(unknown);
		await expect(
			verifyWebhook({ payload: body, headers: headers(secret, {}, body), secret, now: NOW }),
		).resolves.toEqual(unknown);
	});

	it("is reachable from the client without an API key", async () => {
		const secret = newSecret();
		const client = new StatsCC(null, { fetch: () => Promise.reject(new Error("no requests")) });
		const event = await client.webhooks.verify({ payload: BODY, headers: headers(secret), secret, now: NOW });
		expect(event.type).toBe("match.ended");
	});
});

describe("verifyWebhookSignature", () => {
	it("resolves to the raw body once the signature verifies, without parsing it", async () => {
		const secret = newSecret();
		const body = "not json, but signed";
		const verified = await verifyWebhookSignature({
			payload: body,
			headers: headers(secret, {}, body),
			secret,
			now: NOW,
		});

		expect(new TextDecoder().decode(verified)).toBe(body);
	});

	it("gives back the caller's own bytes", async () => {
		const secret = newSecret();
		const payload = new TextEncoder().encode(BODY);
		await expect(verifyWebhookSignature({ payload, headers: headers(secret), secret, now: NOW })).resolves.toEqual(
			payload,
		);
	});

	it("runs the same header, timestamp and signature checks as verifyWebhook", async () => {
		const secret = newSecret();
		await expect(
			verifyWebhookSignature({ payload: BODY, headers: headers(newSecret()), secret, now: NOW }),
		).rejects.toBeInstanceOf(WebhookVerificationError);

		await expect(
			verifyWebhookSignature({ payload: BODY, headers: headers(secret), secret, now: NOW + 301_000 }),
		).rejects.toThrow(/too old/);

		await expect(
			verifyWebhookSignature({ payload: BODY, headers: { "webhook-id": ID }, secret, now: NOW }),
		).rejects.toThrow(/Missing webhook-id/);
	});

	it("is reachable from the client", async () => {
		const secret = newSecret();
		const client = new StatsCC(null);
		const verified = await client.webhooks.verifySignature({
			payload: BODY,
			headers: headers(secret),
			secret,
			now: NOW,
		});

		expect(new TextDecoder().decode(verified)).toBe(BODY);
	});
});

describe("a delivery captured from the webhooks service", () => {
	it.each(["match-ended", "profile-updated"])("verifies %s as it was signed", async (name) => {
		const { secret, headers: sent, body } = delivery(name);
		const now = Number(sent["webhook-timestamp"]) * 1000;
		const event = await verifyWebhook({ payload: body, headers: sent, secret, now });
		expect(event).toEqual(JSON.parse(body));
		expect(event.id).toBe(sent["webhook-id"]);
		const verified = await verifyWebhookSignature({ payload: body, headers: sent, secret, now });
		expect(new TextDecoder().decode(verified)).toBe(body);
	});

	it("leaves rank_points_change out of a match outside ranked", async () => {
		const { secret, headers: sent, body } = delivery("match-ended");
		const now = Number(sent["webhook-timestamp"]) * 1000;
		const event = await verifyWebhook({ payload: body, headers: sent, secret, now });
		expect(event.type).toBe("match.ended");
		if (event.type !== "match.ended") return;
		expect(event.data.mode).toBe("unranked-bomb");
		expect(event.data.profiles.map((profile) => profile.rank_points_change)).toEqual([undefined, undefined]);
		expect(event.data.scores[event.data.profiles[0]?.team ?? -1]).toBe(4);
	});

	it("refuses the delivery once a byte of its body changes", async () => {
		const { secret, headers: sent, body } = delivery("profile-updated");
		const now = Number(sent["webhook-timestamp"]) * 1000;
		await expect(
			verifyWebhook({ payload: body.replace('"level":122', '"level":123'), headers: sent, secret, now }),
		).rejects.toBeInstanceOf(WebhookVerificationError);
	});
});
