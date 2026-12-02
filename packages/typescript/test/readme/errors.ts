// The README's Errors, run by test/readme.test.ts against the documented 429 of the call

import { StatsCC } from "@stats-cc/sdk";
import { documentResponse } from "../document.js";

const statscc = new StatsCC("scc_...", { maxRetries: 0, fetch: async () => documentResponse("get_profile", "429") });
const id = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92";

import { APIError, MissingScopeError, NotFoundError, QuotaExceededError, RateLimitError } from "@stats-cc/sdk";

try {
	await statscc.profiles.get(id);
} catch (error) {
	if (error instanceof NotFoundError) {
		// kind is unknown_profile, also for a hidden profile
	} else if (error instanceof QuotaExceededError) {
		console.log("quota resets in", error.retryAfter, "seconds");
	} else if (error instanceof RateLimitError) {
		console.log("retry in", error.retryAfter, "seconds");
	} else if (error instanceof MissingScopeError) {
		// ask for the scope in the developer dashboard
	} else if (error instanceof APIError) {
		console.error(error.status, error.kind, error.message, error.requestId);
	} else {
		throw error;
	}
}
