import { nextPageNumber, PagePromise } from "../core/pagination.js";
import type { RequestOptions } from "../core/request.js";
import type { LeaderboardEntryEntity, PaginationEntity } from "../generated/siege.js";
import { APIResource, segment } from "./resource.js";
import type { QueryOf, ResponseOf } from "./types.js";

/** The operations that answer a leaderboard page. */
export type LeaderboardOperation =
	| "get_ranked_leaderboard"
	| "get_standard_leaderboard"
	| "get_level_leaderboard"
	| "get_mode_leaderboard"
	| "get_playlist_leaderboard";

/** A page of a leaderboard. Iterate it with `for await` to walk every entry across pages. */
export type LeaderboardPagePromise<K extends LeaderboardOperation> = PagePromise<
	QueryOf<K>,
	ResponseOf<K>,
	LeaderboardEntryEntity
>;

interface LeaderboardPage {
	entries: LeaderboardEntryEntity[];
	pagination: PaginationEntity;
}

/** Leaderboards. Open without a key; a request with a key needs the `leaderboards` scope. */
export class Leaderboards extends APIResource {
	/** `GET /v2/leaderboards/ranked`: the ranked board for a stat, platform and season. */
	getRanked(
		params: QueryOf<"get_ranked_leaderboard">,
		options?: RequestOptions,
	): LeaderboardPagePromise<"get_ranked_leaderboard"> {
		return this.#page("/v2/leaderboards/ranked", params, options);
	}

	/** `GET /v2/leaderboards/standard`: the standard board for a stat, platform and season. */
	getStandard(
		params: QueryOf<"get_standard_leaderboard">,
		options?: RequestOptions,
	): LeaderboardPagePromise<"get_standard_leaderboard"> {
		return this.#page("/v2/leaderboards/standard", params, options);
	}

	/** `GET /v2/leaderboards/level`: profiles by level on a platform, across every season. */
	getLevel(
		params: QueryOf<"get_level_leaderboard">,
		options?: RequestOptions,
	): LeaderboardPagePromise<"get_level_leaderboard"> {
		return this.#page("/v2/leaderboards/level", params, options);
	}

	/** `GET /v2/leaderboards/modes/{mode}`: a mode's board for a stat, platform and season. */
	getMode(
		mode: string,
		params: QueryOf<"get_mode_leaderboard">,
		options?: RequestOptions,
	): LeaderboardPagePromise<"get_mode_leaderboard"> {
		return this.#page(`/v2/leaderboards/modes/${segment(mode)}`, params, options);
	}

	/** `GET /v2/leaderboards/playlists/{playlist}`: a playlist's board for a stat, platform, region and season. */
	getPlaylist(
		playlist: string,
		params: QueryOf<"get_playlist_leaderboard">,
		options?: RequestOptions,
	): LeaderboardPagePromise<"get_playlist_leaderboard"> {
		return this.#page(`/v2/leaderboards/playlists/${segment(playlist)}`, params, options);
	}

	#page<TParams extends { page?: number }, TPage extends LeaderboardPage>(
		path: string,
		params: TParams,
		options: RequestOptions | undefined,
	): PagePromise<TParams, TPage, LeaderboardEntryEntity> {
		return new PagePromise<TParams, TPage, LeaderboardEntryEntity>(params, {
			fetch: (query) => this.request<TPage>({ method: "GET", path, query }, options),
			items: (page) => page.entries,
			next: nextPageNumber,
		});
	}
}
