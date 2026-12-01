// The README's Workers webhook receiver, run by test/readme.test.ts with signed requests

import { verifyWebhook, WebhookVerificationError } from "@stats-cc/sdk";

// Cloudflare Workers, Next.js route handlers, Deno, Bun: anything with a Request
export default {
	async fetch(request: Request, env: { STATSCC_WEBHOOK_SECRET: string }) {
		try {
			const event = await verifyWebhook({
				payload: await request.text(),
				headers: request.headers,
				secret: env.STATSCC_WEBHOOK_SECRET,
			});

			switch (event.type) {
				case "match.ended":
					console.log(event.data.match_id, event.data.profiles);
					break;
				case "profile.updated":
					console.log(event.data.username, event.data.ranks);
					break;
				default:
					// an event type this version does not know yet, returned as received
					break;
			}

			return new Response(null, { status: 204 });
		} catch (error) {
			if (error instanceof WebhookVerificationError) return new Response(null, { status: 400 });
			throw error;
		}
	},
};
