// The README's Subscribing profiles, run by test/readme.test.ts

import { StatsCC } from "@stats-cc/sdk";

const statscc = new StatsCC("scc_...");
const profileId = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92";

const [endpoint] = await statscc.webhooks.list();
if (endpoint === undefined) throw new Error("Add a webhook endpoint in the developer dashboard first");

const { added, already_subscribed } = await statscc.webhooks.profiles.add(endpoint.id, { profile_ids: [profileId] });

for await (const subscription of statscc.webhooks.profiles.list(endpoint.id)) {
	console.log(subscription.profile_id, subscription.created_at);
}

await statscc.webhooks.profiles.remove(endpoint.id, { profile_ids: [profileId] });

console.log(added, already_subscribed);
