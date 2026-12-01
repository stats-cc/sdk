// The README's Types, compiled by test/tsconfig.json

import type { FullProfileEntity, MatchDetailsEntity, QueryOf, ResponseOf } from "@stats-cc/sdk";

type MatchesQuery = QueryOf<"get_profile_matches">;
type Leaderboard = ResponseOf<"get_ranked_leaderboard">;

export type { FullProfileEntity, Leaderboard, MatchDetailsEntity, MatchesQuery };
