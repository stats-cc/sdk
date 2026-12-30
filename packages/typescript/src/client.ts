import type { ConfigCacheOptions } from "./config/cache.js";
import type { Transport } from "./core/request.js";
import type { ResponseMeta } from "./core/response.js";
import { Bans } from "./resources/bans.js";
import { Config } from "./resources/config.js";
import { Distributions } from "./resources/distributions.js";
import { Items } from "./resources/items.js";
import { Leaderboards } from "./resources/leaderboards.js";
import { Matches } from "./resources/matches.js";
import { Profiles } from "./resources/profiles.js";
import { Stats } from "./resources/stats.js";
import { Webhooks } from "./resources/webhooks.js";

/** The production Siege API */
export const DEFAULT_BASE_URL = "https://api.stats.cc/siege";

/** Options of {@link StatsCC}, the second argument after the API key */
export interface ClientOptions {
	/** Defaults to `STATSCC_BASE_URL`, then `https://api.stats.cc/siege` */
	baseURL?: string | undefined;
	/** The fetch to send requests with. Defaults to the global `fetch` */
	fetch?: typeof fetch | undefined;
	/** Milliseconds each attempt may take before it is abandoned and retried. Defaults to 30 000 */
	timeout?: number | undefined;
	/** Retries of a 429 or 5xx response, a timeout or a connection failure. Defaults to 2 */
	maxRetries?: number | undefined;
	/**
	 * Longest `Retry-After` in milliseconds the client waits out before retrying. A longer one throws at once.
	 * Defaults to 60 000
	 */
	maxRetryDelay?: number | undefined;
	/** Headers sent with every request */
	headers?: Record<string, string> | undefined;
	/**
	 * Keeps a copy of `GET /v2/config` for `client.config.cached()`, which a lookup such as `config.rank(slug)` reads.
	 * Off by default. `true` turns it on with the defaults, and options tune it
	 */
	configCache?: boolean | ConfigCacheOptions | undefined;
}

/**
 * The stats.cc Siege API client
 *
 * ```ts
 * const statscc = new StatsCC("scc_...");
 * const profile = await statscc.profiles.get("f67508fb-fd32-414e-8c8c-e1dff7b2eb92");
 * ```
 */
export class StatsCC {
	readonly config: Config;
	readonly profiles: Profiles;
	readonly matches: Matches;
	readonly leaderboards: Leaderboards;
	readonly distributions: Distributions;
	readonly bans: Bans;
	readonly items: Items;
	readonly stats: Stats;
	readonly webhooks: Webhooks;

	#lastResponse: ResponseMeta | null = null;

	/**
	 * @param apiKey The application's API key, secret or publishable. Left out or `undefined`, it is read from the
	 * `STATSCC_API_KEY` environment variable where one exists, and `null` sends no key whatever the environment says.
	 * Every route needs a key, and only webhook verification works without one
	 * @param options Everything else, each with a default
	 */
	constructor(apiKey?: string | null, options: ClientOptions = {}) {
		if (options.fetch === undefined && typeof globalThis.fetch !== "function") {
			throw new TypeError("No global fetch: pass one as the `fetch` option");
		}

		const transport: Transport = {
			apiKey: apiKey === undefined ? (readEnv("STATSCC_API_KEY") ?? null) : apiKey,
			baseURL: options.baseURL ?? readEnv("STATSCC_BASE_URL") ?? DEFAULT_BASE_URL,
			// Called through globalThis, since some runtimes refuse a fetch detached from it
			fetch: options.fetch ?? ((input, init) => globalThis.fetch(input, init)),
			timeout: options.timeout ?? 30_000,
			maxRetries: options.maxRetries ?? 2,
			maxRetryDelay: options.maxRetryDelay ?? 60_000,
			headers: options.headers ?? {},
			onResponse: (meta) => {
				this.#lastResponse = meta;
			},
		};

		this.config = new Config(transport, options.configCache);
		this.profiles = new Profiles(transport);
		this.matches = new Matches(transport);
		this.leaderboards = new Leaderboards(transport);
		this.distributions = new Distributions(transport);
		this.bans = new Bans(transport);
		this.items = new Items(transport);
		this.stats = new Stats(transport);
		this.webhooks = new Webhooks(transport);
	}

	/**
	 * The status, request id, rate-limit and quota state of the latest response this client received, retries
	 * included. With requests in flight at once, prefer `.withResponse()` on the call itself
	 */
	get lastResponse(): ResponseMeta | null {
		return this.#lastResponse;
	}
}

/**
 * A non-empty environment variable, on runtimes that have `process.env`. The SDK compiles without Node's types, so
 * `process` is read through a view of `globalThis` that declares it optional
 */
function readEnv(name: string): string | undefined {
	const scope = globalThis as { process?: { env?: Record<string, string | undefined> } };
	const value = scope.process?.env?.[name]?.trim();
	return value === undefined || value === "" ? undefined : value;
}
