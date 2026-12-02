// The README's cached config lookup, run by test/readme.test.ts

import { StatsCC } from "@stats-cc/sdk";

const id = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92";

const statscc = new StatsCC("scc_...", { configCache: true });

const config = await statscc.config.cached();
const profile = await statscc.profiles.get(id);
const record = profile.ranked_season_records[config.data.constants.slugs.current_season];
const rank = record && config.rank(record.rank);
console.log(rank?.display);
