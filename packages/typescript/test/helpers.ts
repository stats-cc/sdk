import { StatsCC, type ClientOptions } from "../src/index.js";

/** A request the mocked fetch received. */
export interface RecordedRequest {
	method: string;
	url: URL;
	headers: Headers;
	body: unknown;
	signal: AbortSignal | null;
}

type Handler = (request: RecordedRequest, index: number) => Response | Promise<Response>;

/** A fetch that records every request and answers from `handler`, or from a queue of responses. */
export function mockFetch(handler: Handler | Response[]) {
	const requests: RecordedRequest[] = [];
	const fetch = async (input: RequestInfo | URL, init: RequestInit = {}): Promise<Response> => {
		const text = typeof init.body === "string" ? init.body : undefined;
		const request: RecordedRequest = {
			method: init.method ?? "GET",
			url: new URL(String(input)),
			headers: new Headers(init.headers),
			body: text === undefined ? undefined : JSON.parse(text),
			signal: init.signal ?? null,
		};
		const index = requests.push(request) - 1;
		if (Array.isArray(handler)) {
			const response = handler[index];
			if (response === undefined) throw new Error(`no response queued for request ${index + 1}`);
			return response;
		}
		return handler(request, index);
	};
	return { fetch: fetch as typeof globalThis.fetch, requests };
}

/** A JSON response. */
export function json(body: unknown, init: { status?: number; headers?: Record<string, string> } = {}): Response {
	return new Response(JSON.stringify(body), {
		status: init.status ?? 200,
		headers: { "content-type": "application/json", ...init.headers },
	});
}

/** The `request_id` every {@link apiError} body carries. */
export const REQUEST_ID = "req_01JCQ7W8ZK5M3N4P6R8T0V2X4Z";

/** An error response in the API's shape. */
export function apiError(
	status: number,
	kind: string,
	headers: Record<string, string> = {},
	extra: Record<string, unknown> = {},
): Response {
	return json({ kind, message: `${kind} message`, request_id: REQUEST_ID, ...extra }, { status, headers });
}

/** A client on a mocked fetch that answers every request with `body`. */
export function clientReturning(body: unknown, options: ClientOptions = {}) {
	const mock = mockFetch(() => json(body));
	const client = new StatsCC({ apiKey: "scc_test", fetch: mock.fetch, ...options });
	return { client, requests: mock.requests };
}
