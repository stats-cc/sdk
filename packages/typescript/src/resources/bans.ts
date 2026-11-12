import type { APIPromise } from "../core/api-promise.js";
import type { RequestOptions } from "../core/request.js";
import { APIResource } from "./resource.js";
import type { QueryOf, ResponseOf } from "./types.js";

/** Bans. Open without a key; a request with a key needs the `bans` scope. */
export class Bans extends APIResource {
	/** `GET /v2/bans/timeline`: ban counts per reason per UTC bucket. */
	getTimeline(
		params: QueryOf<"get_ban_timeline">,
		options?: RequestOptions,
	): APIPromise<ResponseOf<"get_ban_timeline">> {
		return this.request({ method: "GET", path: "/v2/bans/timeline", query: params }, options);
	}
}
