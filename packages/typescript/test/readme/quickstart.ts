// The README's Quickstart, run by test/readme.test.ts

import { StatsCC } from "@stats-cc/sdk";

const statscc = new StatsCC("scc_...");

const profile = await statscc.profiles.getByUsername("pc", "Nordwind");
console.log(profile.username, profile.level);

const matches = await statscc.profiles.listMatches(profile.id, { playlist: "ranked", limit: 5 });

for (const match of matches) {
	console.log(match.map, match.player_summary.kills);
}
