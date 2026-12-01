// The README's Per-request options, run by test/readme.test.ts

import { StatsCC } from "@stats-cc/sdk";

const statscc = new StatsCC("scc_...");
const id = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92";
const appVersion = "1.0.0";

const controller = new AbortController();

const profile = await statscc.profiles.get(id, undefined, {
	timeout: 5_000,
	maxRetries: 0,
	signal: controller.signal,
	headers: { "x-app-version": appVersion },
});

console.log(profile.id);
