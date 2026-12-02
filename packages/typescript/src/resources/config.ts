import { ConfigCache, type BackgroundRefresh, type ConfigCacheOptions } from "../config/cache.js";
import type { APIPromise } from "../core/api-promise.js";
import { StatsCCError } from "../core/errors.js";
import type { RequestOptions, Transport } from "../core/request.js";
import type { SiegeConfig } from "../generated/siege-config.js";
import { APIResource } from "./resource.js";
import type { ResponseOf } from "./types.js";

/** Options of the config routes */
export interface ConfigParams {
	/** Language for the `display` strings, as a Ubisoft locale code such as `fr`. Falls back to English */
	locale?: string | undefined;
}

/**
 * Game concepts every other response refers to by slug: seasons, ranks, operators, maps, modes, platforms. Takes a key
 * with any scopes and never counts against the quota
 *
 * With the client's `configCache` option on, `cached()` keeps a copy of `GET /v2/config` and refetches it once it is
 * older than the refresh interval, and `startBackgroundRefresh()` keeps it current on a timer
 */
export class Config extends APIResource {
	readonly #cache: ConfigCache | undefined;

	/** `cache` is the client's `configCache` option: `true` or options turn the cache on */
	constructor(transport: Transport, cache: boolean | ConfigCacheOptions | undefined) {
		super(transport);
		const options = cache === true ? {} : cache === false ? undefined : cache;
		this.#cache =
			options === undefined ? undefined : new ConfigCache(() => this.get({ locale: options.locale }), options);
	}

	/**
	 * `GET /v2/config`: every slug other responses use, with display strings. Never rate limited or counted. Always
	 * fetches, and never reads or fills the cache
	 */
	get(params: ConfigParams = {}, options?: RequestOptions): APIPromise<ResponseOf<"get_config">> {
		return this.request({ method: "GET", path: "/v2/config", headers: { "x-locale": params.locale } }, options);
	}

	/**
	 * `GET /v2/config/objects`: every weapon and gadget, keyed by game id. Rate limited, and a key that may not be
	 * used, such as a revoked application's, answers 403
	 */
	objects(params: ConfigParams = {}, options?: RequestOptions): APIPromise<ResponseOf<"get_config_objects">> {
		return this.request(
			{ method: "GET", path: "/v2/config/objects", headers: { "x-locale": params.locale } },
			options,
		);
	}

	/**
	 * The cached config. The first call fetches it, and later calls return the same copy without a request until it is
	 * older than the refresh interval. A refetch that fails keeps the old copy, passing the error to `onRefreshError`.
	 * Throws {@link StatsCCError} when the client's `configCache` option is off
	 */
	async cached(): Promise<SiegeConfig> {
		return this.#enabledCache().get();
	}

	/**
	 * Fetches the config into the cache now, joining a fetch already in flight, and throws its error when it fails.
	 * Throws {@link StatsCCError} when the client's `configCache` option is off
	 */
	async refresh(): Promise<SiegeConfig> {
		return this.#enabledCache().refresh();
	}

	/**
	 * Refreshes the cache every refresh interval, and at once when it holds no copy yet, sending each failure to
	 * `onRefreshError`. It never keeps a process alive. Throws {@link StatsCCError} when the client's `configCache`
	 * option is off
	 *
	 * ```ts
	 * using refresh = client.config.startBackgroundRefresh();
	 * ```
	 */
	startBackgroundRefresh(): BackgroundRefresh {
		return this.#enabledCache().startBackgroundRefresh();
	}

	#enabledCache(): ConfigCache {
		if (this.#cache === undefined) {
			throw new StatsCCError("The config cache is off: turn it on with the client's `configCache` option");
		}

		return this.#cache;
	}
}
