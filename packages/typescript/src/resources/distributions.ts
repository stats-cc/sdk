import type { APIPromise } from "../core/api-promise.js";
import type { RequestOptions } from "../core/request.js";
import { APIResource } from "./resource.js";
import type { QueryOf, ResponseOf } from "./types.js";

/** Rank distributions and the Community Wrapped. Need a key with the `leaderboards` scope */
export class Distributions extends APIResource {
	/** `GET /v2/distributions/ranks`: how many ranked players hold each rank in a season */
	getRanks(
		params?: QueryOf<"get_rank_distribution">,
		options?: RequestOptions,
	): APIPromise<ResponseOf<"get_rank_distribution">> {
		return this.request({ method: "GET", path: "/v2/distributions/ranks", query: params }, options);
	}

	/** `GET /v2/distributions/wrapped`: the whole Siege community's stats.cc Wrapped, its year in review */
	getWrapped(options?: RequestOptions): APIPromise<ResponseOf<"get_community_wrapped">> {
		return this.request({ method: "GET", path: "/v2/distributions/wrapped" }, options);
	}
}
