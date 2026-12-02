import { APIPromise } from "./api-promise.js";
import { APIConnectionError, APIError, APITimeoutError, APIUserAbortError, StatsCCError } from "./errors.js";
import { readResponseMeta, type APIResponse, type ResponseMeta } from "./response.js";
import { retryDelayMs, sleep } from "./retry.js";
import { VERSION } from "../version.js";

/** Options any single request takes, overriding the client's */
export interface RequestOptions {
	/** Milliseconds each attempt may take, its body included, before it is abandoned and retried */
	timeout?: number | undefined;
	/** Aborts the request and any retry still to come */
	signal?: AbortSignal | undefined;
	/** Extra headers for this request */
	headers?: Record<string, string> | undefined;
	/** Retries of a 429 or 5xx response, a timeout or a connection failure */
	maxRetries?: number | undefined;
}

/** One API call, as a resource describes it */
export interface RequestSpec {
	method: "GET" | "POST" | "PUT" | "DELETE";
	/** The path after the base URL, with each path parameter already percent-encoded */
	path: string;
	/** Query parameters. `undefined` and `null` are left out, and an array repeats its parameter once per item */
	query?: object | undefined;
	/** Headers of this operation. `undefined` and `null` are left out */
	headers?: Record<string, string | null | undefined> | undefined;
	/** The JSON body, or `undefined` for none */
	body?: unknown;
}

/** Settings the client resolved from its options */
export interface Transport {
	apiKey: string | null;
	baseURL: string;
	fetch: typeof fetch;
	timeout: number;
	maxRetries: number;
	maxRetryDelay: number;
	headers: Record<string, string>;
	/** Called with every response, retries included, before its body is read */
	onResponse: (meta: ResponseMeta) => void;
}

/** What one attempt sends, the same on every retry */
interface Attempt {
	url: string;
	init: RequestInit;
	timeout: number;
	signal: AbortSignal | undefined;
}

/** Sends a request with retries and returns it as an {@link APIPromise} */
export function request<T>(transport: Transport, spec: RequestSpec, options: RequestOptions = {}): APIPromise<T> {
	return new APIPromise(send<T>(transport, spec, options));
}

async function send<T>(transport: Transport, spec: RequestSpec, options: RequestOptions): Promise<APIResponse<T>> {
	const attempt: Attempt = {
		url: buildURL(transport.baseURL, spec.path, spec.query),
		init: {
			method: spec.method,
			headers: buildHeaders(transport, spec, options),
			body: spec.body === undefined ? null : JSON.stringify(spec.body),
		},
		timeout: options.timeout ?? transport.timeout,
		signal: options.signal,
	};

	const policy = { maxRetries: options.maxRetries ?? transport.maxRetries, maxRetryDelay: transport.maxRetryDelay };

	for (let retries = 0; ; retries++) {
		try {
			return await sendOnce<T>(transport, attempt);
		} catch (error) {
			const delay = error instanceof StatsCCError ? retryDelayMs(error, retries, policy) : null;
			if (delay === null) throw error;
			await sleep(delay, options.signal).catch((reason: unknown) => {
				throw new APIUserAbortError("Request aborted", { cause: reason });
			});
		}
	}
}

/** Sends one attempt under its own timeout, and throws the {@link StatsCCError} the caller should see on failure */
async function sendOnce<T>(transport: Transport, attempt: Attempt): Promise<APIResponse<T>> {
	const scope = attemptScope(attempt.timeout, attempt.signal);

	try {
		const response = await transport.fetch(attempt.url, { ...attempt.init, signal: scope.signal });
		const meta = readResponseMeta(response);
		transport.onResponse(meta);
		if (!response.ok) {
			const body = await readBody(response).catch(() => undefined);
			throw APIError.from({
				status: response.status,
				headers: response.headers,
				body,
				rateLimit: meta.rateLimit,
				quota: meta.quota,
			});
		}

		return { data: (await readBody(response)) as T, response: meta };
	} catch (error) {
		if (scope.signal.aborted) throw scope.failure(error);
		if (error instanceof StatsCCError) throw error;
		throw new APIConnectionError("Connection to the API failed", { cause: error });
	} finally {
		scope.clear();
	}
}

function buildURL(baseURL: string, path: string, query: RequestSpec["query"]): string {
	const url = new URL(baseURL.replace(/\/+$/, "") + path);
	const entries: [string, unknown][] = Object.entries(query ?? {});

	for (const [key, value] of entries) {
		const values: unknown[] = Array.isArray(value) ? value : [value];

		for (const item of values) {
			if (item !== undefined && item !== null) url.searchParams.append(key, String(item));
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

/** Browsers refuse a script's `user-agent` header, so none is sent from one */
function isBrowser(): boolean {
	const scope: { window?: { document?: unknown } } = globalThis;
	return scope.window?.document !== undefined;
}

/**
 * The body as JSON when the response says it is JSON, else as text, and `undefined` when empty. A success that claims
 * JSON and is not throws, since no generated type could describe it
 */
async function readBody(response: Response): Promise<unknown> {
	const text = await response.text();
	if (text === "") return undefined;
	if (!(response.headers.get("content-type") ?? "").includes("json")) return text;

	try {
		return JSON.parse(text);
	} catch {
		if (response.ok) throw new StatsCCError(`The API answered ${response.status} with a body that is not JSON`);
		return text;
	}
}

/** One signal for a single attempt, aborted by the caller's signal or by the attempt's timeout */
function attemptScope(timeout: number, signal: AbortSignal | undefined) {
	const controller = new AbortController();
	const timeoutError = new APITimeoutError(`Request timed out after ${timeout} ms`);
	const onAbort = () => controller.abort(signal?.reason);
	if (signal?.aborted) onAbort();
	else signal?.addEventListener("abort", onAbort, { once: true });
	const timer = setTimeout(() => controller.abort(timeoutError), timeout);

	return {
		signal: controller.signal,
		/** The error for an attempt the caller or the timeout aborted */
		failure(cause: unknown): StatsCCError {
			if (signal?.aborted) return new APIUserAbortError("Request aborted", { cause: signal.reason });
			if (controller.signal.reason === timeoutError) return timeoutError;
			return new APIConnectionError("Connection to the API failed", { cause });
		},
		clear() {
			clearTimeout(timer);
			signal?.removeEventListener("abort", onAbort);
		},
	};
}
