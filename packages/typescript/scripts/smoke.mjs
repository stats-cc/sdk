// Runs the built ESM package end to end on a stub fetch: a request, a typed error and a webhook verification.
import assert from "node:assert/strict";
import { createHmac } from "node:crypto";
import { NotFoundError, StatsCC, verifyWebhook } from "@stats-cc/sdk";

const responses = [
	new Response(JSON.stringify({ id: "p1" }), {
		headers: { "content-type": "application/json", "x-request-id": "req_01JCQ7W8ZK5M3N4P6R8T0V2X4Z" },
	}),
	new Response(JSON.stringify({ kind: "unknown_profile", message: "Profile not found" }), {
		status: 404,
		headers: { "content-type": "application/json" },
	}),
];
const client = new StatsCC({ apiKey: "scc_smoke", fetch: async () => responses.shift() });
assert.deepEqual(await client.profiles.get("p1"), { id: "p1" });
assert.equal(client.lastResponse.requestId, "req_01JCQ7W8ZK5M3N4P6R8T0V2X4Z");
await assert.rejects(client.profiles.get("p2"), NotFoundError);

const key = Buffer.from("c21va2Utc2VjcmV0LXNtb2tlLXNlY3JldA==", "base64");
const eventId = "evt_01JCQ7W8ZK5M3N4P6R8T0V2X4Z";
const body = JSON.stringify({ id: eventId, type: "profile.updated", created_at: "", data: {} });
const timestamp = String(Math.floor(Date.now() / 1000));
const signature = createHmac("sha256", key).update(`${eventId}.${timestamp}.${body}`).digest("base64");
const event = await verifyWebhook({
	payload: body,
	headers: { "webhook-id": eventId, "webhook-timestamp": timestamp, "webhook-signature": `v1,${signature}` },
	secret: "whsec_c21va2Utc2VjcmV0LXNtb2tlLXNlY3JldA==",
});
assert.equal(event.type, "profile.updated");
assert.equal(event.id, eventId);
console.log("esm smoke ok");
