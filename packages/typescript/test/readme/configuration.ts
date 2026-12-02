// The README's Configuration, run by test/readme.test.ts

import { StatsCC } from "@stats-cc/sdk";

const customFetch: typeof fetch = (input, init) => fetch(input, init);

const statscc = new StatsCC("scc_...", {
	baseURL: "https://api.stats.cc/siege", // defaults to STATSCC_BASE_URL, then this
	timeout: 30_000, // ms per attempt, and a timed-out attempt is retried
	maxRetries: 2, // retries of a 429, a 5xx, a timeout or a connection failure
	maxRetryDelay: 60_000, // the longest Retry-After, in ms, worth waiting out
	headers: { "x-my-header": "value" }, // sent with every request
	fetch: customFetch, // defaults to the global fetch
	configCache: true, // keep a copy of the config, off by default
});

await statscc.config.get();
