// The README's Express webhook receiver, served by test/readme.test.ts on a free port

import { verifyWebhook, type WebhookEvent } from "@stats-cc/sdk";
import express from "express";

/** The secret the test signs its requests with */
export const config = { webhookSecret: "whsec_c21va2Utc2VjcmV0LXJlYWRtZS1leHByZXNz" };

/** Every event the route handled, in order */
export const handled: WebhookEvent[] = [];

export const app = express();

async function handle(event: WebhookEvent): Promise<void> {
	handled.push(event);
}

// Express: keep the body raw on this route, and keep the endpoint's secret in your config
app.post("/webhooks/statscc", express.raw({ type: "application/json" }), async (req, res) => {
	const event = await verifyWebhook({ payload: req.body, headers: req.headers, secret: config.webhookSecret });
	res.sendStatus(204);
	await handle(event);
});
