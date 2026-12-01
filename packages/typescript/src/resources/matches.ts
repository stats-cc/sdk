import type { APIPromise } from "../core/api-promise.js";
import type { RequestOptions } from "../core/request.js";
import { APIResource, segment } from "./resource.js";
import type { BodyOf, ResponseOf } from "./types.js";

/** Matches. Needs the `matches` scope. */
export class Matches extends APIResource {
	/** `GET /v2/matches/{match_id}`: one match with its rounds and every participating profile. */
	get(matchId: string, options?: RequestOptions): APIPromise<ResponseOf<"get_match">> {
		return this.request({ method: "GET", path: `/v2/matches/${segment(matchId)}` }, options);
	}

	/** `POST /v2/matches/batch`: a minimal view of up to 10 matches. Counts once against the quota, whatever the number of ids. */
	batch(body: BodyOf<"batch_matches">, options?: RequestOptions): APIPromise<ResponseOf<"batch_matches">> {
		return this.request({ method: "POST", path: "/v2/matches/batch", body }, options);
	}

	/** `GET /v2/matches/recent`: the most recent ranked and quick match games. */
	listRecent(options?: RequestOptions): APIPromise<ResponseOf<"get_recent_matches">> {
		return this.request({ method: "GET", path: "/v2/matches/recent" }, options);
	}
}
