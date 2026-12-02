// The README's signature-only verification and secret roll, run by test/readme.test.ts on a request signed with both
// the old and the new secret

import { verifyWebhook, verifyWebhookSignature } from "@stats-cc/sdk";
import { signedRequest } from "../helpers.js";

const env = {
	STATSCC_WEBHOOK_SECRET: "whsec_c21va2Utc2VjcmV0LXJlYWRtZS1uZXc=",
	STATSCC_WEBHOOK_SECRET_NEW: "whsec_c21va2Utc2VjcmV0LXJlYWRtZS1uZXc=",
	STATSCC_WEBHOOK_SECRET_OLD: "whsec_c21va2Utc2VjcmV0LXJlYWRtZS1vbGQ=",
};

const { payload, headers } = signedRequest("match-ended", [
	env.STATSCC_WEBHOOK_SECRET_OLD,
	env.STATSCC_WEBHOOK_SECRET_NEW,
]);

const body: Uint8Array = await verifyWebhookSignature({ payload, headers, secret: env.STATSCC_WEBHOOK_SECRET });

await verifyWebhook({ payload, headers, secret: [env.STATSCC_WEBHOOK_SECRET_NEW, env.STATSCC_WEBHOOK_SECRET_OLD] });

console.log(body.byteLength === new TextEncoder().encode(payload).byteLength);
