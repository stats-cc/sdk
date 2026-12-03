import { StatsCCError } from "../core/errors.js";
import { SiegeConfig } from "../generated/siege-config.js";
import type { ConfigEntity } from "../generated/siege.js";

const DEFAULT_REFRESH_INTERVAL_MS = 3_600_000;
/** How long `cached()` keeps serving a stale copy after a failed fetch before it tries again */
const RETRY_AFTER_FAILURE_MS = 60_000;

/** How the client keeps its copy of `GET /v2/config`, turned on by the `configCache` client option */
export interface ConfigCacheOptions {
	/**
	 * Milliseconds a copy stays current. A `cached()` call after that fetches a new one. Defaults to an hour, and the
	 * client throws a `RangeError` for a value that is not a positive number
	 */
	refreshInterval?: number | undefined;
	/** Language of the `display` strings, as a Ubisoft locale code such as `fr`. Defaults to English */
	locale?: string | undefined;
	/** The clock a copy's age is read from. Defaults to the system clock */
	now?: (() => Date) | undefined;
	/**
	 * Receives the error of a failed refresh that left an older copy in use, and of each failed background refresh. A
	 * failure with no copy to fall back on is thrown instead. After a failure, `cached()` serves the older copy for a
	 * minute before it fetches again
	 */
	onRefreshError?: ((error: StatsCCError) => void) | undefined;
}

/** A background refresh started by `client.config.startBackgroundRefresh()`, running until stopped */
export interface BackgroundRefresh {
	/** Stops refreshing. A fetch already in flight still completes and fills the cache */
	stop(): void;
	/** Stops refreshing at the end of a `using` block */
	[Symbol.dispose](): void;
}

/**
 * One client's copy of the config. At most one fetch runs at a time, and every caller asking while it runs waits for
 * that fetch
 */
export class ConfigCache {
	readonly #fetch: () => Promise<ConfigEntity>;
	readonly #refreshInterval: number;
	readonly #now: () => Date;
	readonly #onRefreshError: ((error: StatsCCError) => void) | undefined;
	#current: SiegeConfig | undefined;
	#inFlight: Promise<SiegeConfig> | undefined;
	/** When the last fetch failed, cleared by one that succeeds */
	#failedAt: number | undefined;
	/** The failure last passed to `onRefreshError`, so every caller that waited on one failed fetch reports it once */
	#reported: unknown;

	/** `fetch` gets the config in the locale the options name */
	constructor(fetch: () => Promise<ConfigEntity>, options: ConfigCacheOptions) {
		this.#fetch = fetch;
		this.#refreshInterval = options.refreshInterval ?? DEFAULT_REFRESH_INTERVAL_MS;
		if (!(this.#refreshInterval > 0)) {
			throw new RangeError("The config cache's refreshInterval must be a positive number of milliseconds");
		}

		this.#now = options.now ?? (() => new Date());
		this.#onRefreshError = options.onRefreshError;
	}

	/**
	 * The cached copy, fetching one when there is none or it is older than the refresh interval. Within a minute of a
	 * failed fetch, a stale copy is returned without trying again
	 */
	async get(): Promise<SiegeConfig> {
		const current = this.#current;
		if (current === undefined) return this.refresh();
		const now = this.#now().getTime();
		if (now - current.fetchedAt.getTime() <= this.#refreshInterval) return current;
		if (this.#failedAt !== undefined && now - this.#failedAt < RETRY_AFTER_FAILURE_MS) return current;

		try {
			return await this.refresh();
		} catch (error) {
			this.#report(error);
			return current;
		}
	}

	/** Fetches a new copy, or joins the fetch already in flight */
	refresh(): Promise<SiegeConfig> {
		this.#inFlight ??= this.#fetchCopy().finally(() => {
			this.#inFlight = undefined;
		});

		return this.#inFlight;
	}

	/** Refreshes every refresh interval, and at once when there is no copy yet */
	startBackgroundRefresh(): BackgroundRefresh {
		const tick = () => {
			this.refresh().catch((error: unknown) => {
				this.#report(error);
			});
		};

		const timer = setInterval(tick, this.#refreshInterval);
		unref(timer);
		if (this.#current === undefined) tick();
		const stop = () => clearInterval(timer);
		return { stop, [Symbol.dispose]: stop };
	}

	async #fetchCopy(): Promise<SiegeConfig> {
		let data: ConfigEntity;

		try {
			data = await this.#fetch();
		} catch (error) {
			this.#failedAt = this.#now().getTime();
			throw error;
		}

		this.#failedAt = undefined;
		this.#current = SiegeConfig.from(data, this.#now());
		return this.#current;
	}

	#report(error: unknown): void {
		if (error === this.#reported) return;
		this.#reported = error;
		const failure =
			error instanceof StatsCCError ? error : new StatsCCError("Config refresh failed", { cause: error });
		this.#onRefreshError?.(failure);
	}
}

/** Lets the process exit while a timer runs, on runtimes whose timers keep it alive, such as Node, Deno and Bun */
function unref(timer: unknown): void {
	if (typeof timer === "object" && timer !== null && "unref" in timer && typeof timer.unref === "function") {
		timer.unref();
	}
}
