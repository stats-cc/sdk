// The README's Rate limits and quota, run by test/readme.test.ts with the headers of a captured response

import { StatsCC } from "@stats-cc/sdk";
import { documentBody } from "../document.js";
import { fixture, json } from "../helpers.js";

const { headers } = fixture("profile-matches-short-page");
const statscc = new StatsCC("scc_...", { fetch: async () => json(documentBody("get_profile"), { headers }) });
const id = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92";

await statscc.profiles.get(id);
const quota = statscc.lastResponse?.quota;
const rateLimit = statscc.lastResponse?.rateLimit;
console.log(`${quota?.remaining} of ${quota?.limit} left until ${quota?.resetAt.toISOString()}`);
console.log(`${rateLimit?.remaining} requests left in the bucket, full in ${rateLimit?.reset} s`);

const { data: profile, response } = await statscc.profiles.get(id).withResponse();
console.log(response.quota?.remaining);

console.log(profile.id);
