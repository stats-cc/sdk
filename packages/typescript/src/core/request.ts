import { APIPromise } from "./api-promise.js";
import { APIConnectionError, APIError, APITimeoutError, APIUserAbortError, StatsCCError } from "./errors.js";
import { readResponseMeta, type APIResponse, type ResponseMeta } from "./response.js";
import { isRetryableStatus, retryDelayMs, sleep } from "./retry.js";
import { VERSION } from "../version.js";

/** Options any single request takes, overriding the client's. */
export interface RequestOptions {
	/** Milliseconds each attempt may take, its body included, before it is abandoned and retried. */
	timeout?: number | undefined;
	/** Aborts the request and any retry still to come. */
	signal?: AbortSignal | undefined;
	/** Extra headers for this request. */
	headers?: Record<string, string> | undefined;
	/** Retries of a 429 or 5xx response, a timeout or a connection failure. */
	maxRetries?: number | undefined;
}

/** One API call, as a resource describes it. */
export interface RequestSpec {
	method: "GET" | "POST" | "PUT" | "DELETE";
	path: string;
	/** Query parameters. `undefined` and `null` are left out, and an array repeats its parameter once per item. */
	query?: object | undefined;
	headers?: Record<string, string | null | undefined>;
	body?: unknown;
}

/** Settings the client resolved from its options. */
export interface Transport {
	apiKey: string | null;
	baseURL: string;
	fetch: typeof fetch;
	timeout: number;
	maxRetries: number;
	maxRetryDelay: number;
	headers: Record<string, string>;
	onResponse: (meta: ResponseMeta) => void;
}

/** Sends a request with retries and returns it as an {@link APIPromise}. */
export function request<T>(transport: Transport, spec: RequestSpec, options: RequestOptions = {}): APIPromise<T> {
	return new APIPromise(send<T>(transport, spec, options));
}

async function send<T>(transport: Transport, spec: RequestSpec, options: RequestOptions): Promise<APIResponse<T>> {
	const url = buildURL(transport.baseURL, spec.path, spec.query);
	const headers = buildHeaders(transport, spec, options);
	const body = spec.body === undefined ? null : JSON.stringify(spec.body);
	const maxRetries = options.maxRetries ?? transport.maxRetries;
	const timeout = options.timeout ?? transport.timeout;

	for (let attempt = 0; ; attempt++) {
		const scope = attemptScope(timeout, options.signal);
		let delay: number;
		try {
			const response = await transport.fetch(url, { method: spec.method, headers, body, signal: scope.signal });
			const meta = readResponseMeta(response);
			transport.onResponse(meta);

			if (response.ok) {
				return { data: (await readBody(response)) as T, response: meta };
			}

			const error = APIError.from({
				status: response.status,
				headers: response.headers,
				body: await readBody(response).catch(() => undefined),
				rateLimit: meta.rateLimit,
				quota: meta.quota,
			});
			if (attempt >= maxRetries || !isRetryableStatus(error.status, error.kind)) throw error;
			delay = retryDelayMs(attempt + 1, response.headers);
			if (delay > transport.maxRetryDelay) throw error;
		} catch (error) {
			if (error instanceof StatsCCError && !scope.signal.aborted) throw error;
			const failure = scope.failure(error);
			if (failure instanceof APIUserAbortError || attempt >= maxRetries) throw failure;
			delay = retryDelayMs(attempt + 1, null);
		} finally {
			scope.clear();
		}

		try {
			await sleep(delay, options.signal);
		} catch (error) {
			throw new APIUserAbortError("Request aborted", { cause: error });
		}
	}
}

function buildURL(baseURL: string, path: string, query: RequestSpec["query"]): string {
	const url = new URL(baseURL.replace(/\/+$/, "") + path);
	for (const [key, value] of Object.entries(query ?? {}) as [string, unknown][]) {
		if (value === undefined || value === null) continue;
		if (Array.isArray(value)) {
			for (const item of value as unknown[]) url.searchParams.append(key, String(item));
		} else {
			url.searchParams.set(key, String(value));
		}
	}
	return url.toString();
}

function buildHeaders(transport: Transport, spec: RequestSpec, options: RequestOptions): Record<string, string> {
	const headers: Record<string, string> = { accept: "application/json" };
	if (transport.apiKey !== null) headers["x-api-key"] = transport.apiKey;
	if (spec.body !== undefined) headers["content-type"] = "application/json";
	if (!isBrowser()) headers["user-agent"] = `stats-cc-sdk-typescript/${VERSION}`;
	for (const source of [transport.headers, spec.headers ?? {}, options.headers ?? {}]) {
		for (const [key, value] of Object.entries(source)) {
			if (value !== undefined && value !== null) headers[key.toLowerCase()] = value;
		}
	}
	return headers;
}

async function readBody(response: Response): Promise<unknown> {
	if (response.status === 204) return undefined;
	const text = await response.text();
	if (text === "") return undefined;
	const type = response.headers.get("content-type") ?? "";
	if (!type.includes("json")) return text;
	try {
		return JSON.parse(text);
	} catch {
		if (response.ok) throw new StatsCCError(`The API answered ${response.status} with a body that is not JSON`);
		return text;
	}
}

/** One signal for a single attempt, aborted by the caller's signal or by the attempt's timeout. */
function attemptScope(timeout: number, signal: AbortSignal | undefined) {
	const controller = new AbortController();
	const timeoutError = new APITimeoutError(`Request timed out after ${timeout} ms`);
	const onAbort = () => controller.abort(signal?.reason);
	if (signal?.aborted) onAbort();
	else signal?.addEventListener("abort", onAbort, { once: true });
	const timer = setTimeout(() => controller.abort(timeoutError), timeout);

	return {
		signal: controller.signal,
		/** Translates a fetch or body-read failure into the error the caller sees. */
		failure(error: unknown): StatsCCError {
			if (signal?.aborted) return new APIUserAbortError("Request aborted", { cause: signal.reason });
			if (controller.signal.reason === timeoutError) return timeoutError;
			return new APIConnectionError("Connection to the API failed", { cause: error });
		},
		clear() {
			clearTimeout(timer);
			signal?.removeEventListener("abort", onAbort);
		},
	};
}

function isBrowser(): boolean {
	const scope = globalThis as { window?: { document?: unknown } };
	return typeof scope.window?.document !== "undefined";
}
