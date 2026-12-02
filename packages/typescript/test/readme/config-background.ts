// The README's background config refresh, run by test/readme.test.ts

import { RankSlug, StatsCC } from "@stats-cc/sdk";

const statscc = new StatsCC("scc_...", {
	configCache: {
		refreshInterval: 15 * 60_000, // ms a copy stays current
		locale: "fr", // display strings in French
		onRefreshError: (error) => console.warn("config refresh failed:", error.message),
	},
});

const refresh = statscc.config.startBackgroundRefresh();
const gold = (await statscc.config.cached()).rank(RankSlug("v7-gold-ii"));
console.log(gold?.display);
refresh.stop();
