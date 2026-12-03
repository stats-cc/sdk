// The README's Pagination, run by test/readme.test.ts over lists of two pages

import { StatsCC } from "@stats-cc/sdk";
import { pagedDocumentFetch } from "../document.js";

const statscc = new StatsCC("scc_...", { fetch: pagedDocumentFetch(2) });
const profileId = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92";

// `for await` fetches the next page whenever one runs out, and each page is a request, so stop early
for await (const entry of statscc.leaderboards.getRanked({ stat: "rp", platform: "pc" })) {
	console.log(entry.position, entry.profile.username);
	if (entry.position >= 250) break;
}

const items = await statscc.items.search({ name: "black ice" }).toArray({ maxItems: 250 });

for await (const page of statscc.items.search({ name: "black ice", per_page: 100 }).pages()) {
	console.log(page.pagination.page, "of", page.pagination.total_pages);
}

// Match history pages backwards through `before`, stopping at a short page
const recent = await statscc.profiles.listMatches(profileId, { playlist: "ranked" }).toArray({ maxItems: 100 });

console.log(items.length, recent.length);
