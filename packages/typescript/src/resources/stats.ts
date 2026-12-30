import type { APIPromise } from "../core/api-promise.js";
import type { RequestOptions } from "../core/request.js";
import { APIResource } from "./resource.js";
import type { ResponseOf } from "./types.js";

/** Site-wide stats. Need a key with the `matches` scope */
export class Stats extends APIResource {
	/** `GET /v2/stats`: how many players stats.cc tracks and how many are playing now, refreshed about every minute */
	get(options?: RequestOptions): APIPromise<ResponseOf<"get_stats">> {
		return this.request({ method: "GET", path: "/v2/stats" }, options);
	}
}
