import type { APIPromise } from "../core/api-promise.js";
import type { RequestOptions } from "../core/request.js";
import { APIResource } from "./resource.js";
import type { ResponseOf } from "./types.js";

/** Options of the config routes. */
export interface ConfigParams {
	/** Language for the `display` strings, as a Ubisoft locale code such as `fr`. Falls back to English. */
	locale?: string | undefined;
}

/**
 * Game concepts every other response refers to by slug: seasons, ranks, operators, maps, modes, platforms. Takes a key
 * with any scopes and never counts against the quota.
 */
export class Config extends APIResource {
	/** `GET /v2/config`: every slug other responses use, with display strings. Never rate limited or counted. */
	get(params: ConfigParams = {}, options?: RequestOptions): APIPromise<ResponseOf<"get_config">> {
		return this.request({ method: "GET", path: "/v2/config", headers: { "x-locale": params.locale } }, options);
	}

	/**
	 * `GET /v2/config/objects`: every weapon and gadget, keyed by game id. Rate limited; a key that may not be used,
	 * such as a revoked application's, answers 403.
	 */
	objects(params: ConfigParams = {}, options?: RequestOptions): APIPromise<ResponseOf<"get_config_objects">> {
		return this.request(
			{ method: "GET", path: "/v2/config/objects", headers: { "x-locale": params.locale } },
			options,
		);
	}
}
