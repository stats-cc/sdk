import { APIPromise } from "./api-promise.js";
import { APIConnectionError, APIError, APITimeoutError, APIUserAbortError, StatsCCError } from "./errors.js";
import { readResponseMeta, type APIResponse, type ResponseMeta } from "./response.js";
import { isRetryableStatus, retryDelayMs, sleep } from "./retry.js";
import { VERSION } from "../version.js";

/** Options any single request takes, overriding the client's. */
export interface RequestOptions {
	/** Milliseconds before the request, each retry included, is abandoned. */
	timeout?: number | undefined;
	/** Aborts the request, its retries included. */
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
	/** Query parameters. `undefined` and `null` are left out, and arrays are sent comma separated. */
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
	const body = spec.body === undefined ? undefined : JSON.stringify(spec.body);
	const maxRetries = options.maxRetries ?? transport.maxRetries;
	const deadline = withTimeout(options.timeout ?? transport.timeout, options.signal);

	try {
		for (let attempt = 0; ; attempt++) {
			let response: Response;
			try {
				response = await transport.fetch(url, {
					method: spec.method,
					headers,
					body: body ?? null,
					signal: deadline.signal,
				});
			} catch (error) {
				const failure = deadline.failure(error);
				if (failure instanceof APIUserAbortError || attempt >= maxRetries) throw failure;
				await deadline.sleep(retryDelayMs(attempt + 1, null));
				continue;
			}

			const meta = readResponseMeta(response);
			transport.onResponse(meta);

			if (response.ok) {
				return { data: (await readBody(response)) as T, response: meta };
			}

			const errorBody = await readBody(response).catch(() => undefined);
			const error = APIError.from({
				status: response.status,
				headers: response.headers,
				body: errorBody,
				rateLimit: meta.rateLimit,
				quota: meta.quota,
			});
			if (attempt >= maxRetries || !isRetryableStatus(error.status, error.kind)) throw error;
			const delay = retryDelayMs(attempt + 1, response.headers);
			if (delay > transport.maxRetryDelay) throw error;
			await deadline.sleep(delay);
		}
	} finally {
		deadline.clear();
	}
}

function buildURL(baseURL: string, path: string, query: RequestSpec["query"]): string {
	const url = new URL(baseURL.replace(/\/+$/, "") + path);
	for (const [key, value] of Object.entries(query ?? {}) as [string, unknown][]) {
		if (value === undefined || value === null) continue;
		url.searchParams.set(key, Array.isArray(value) ? value.join(",") : String(value));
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

/**
 * One signal covering the caller's abort and the request's timeout, which spans every retry, with a sleep that
 * honors both.
 */
function withTimeout(timeout: number, signal: AbortSignal | undefined) {
	const controller = new AbortController();
	const timeoutError = new APITimeoutError(`Request timed out after ${timeout} ms`);
	const onAbort = () => controller.abort(signal?.reason);
	if (signal?.aborted) onAbort();
	else signal?.addEventListener("abort", onAbort, { once: true });
	const timer = setTimeout(() => controller.abort(timeoutError), timeout);

	return {
		signal: controller.signal,
		/** Translates a fetch or sleep failure into the error the caller sees. */
		failure(error: unknown): StatsCCError {
			if (signal?.aborted) return new APIUserAbortError("Request aborted", { cause: signal.reason });
			if (controller.signal.reason === timeoutError) return timeoutError;
			return new APIConnectionError("Connection to the API failed", { cause: error });
		},
		async sleep(ms: number): Promise<void> {
			try {
				await sleep(ms, controller.signal);
			} catch (error) {
				throw this.failure(error);
			}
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
