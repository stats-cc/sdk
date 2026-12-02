import { createHmac } from "node:crypto";
import { readFileSync } from "node:fs";

/** A request the client sent through {@link recordingFetch} */
export interface RecordedRequest {
	method: string;
	url: URL;
	headers: Headers;
	body: unknown;
	signal: AbortSignal | null;
}

/** A response captured from the API, as `test/fixtures/responses/<case>.json` holds it */
export interface Fixture {
	status: number;
	headers: Record<string, string>;
	body: unknown;
}

type Handler = (request: RecordedRequest, index: number) => Response | Promise<Response>;

/**
 * A `fetch` for the client's `fetch` option that records every request and answers it from `handler`, or from a queue
 * of responses in order
 */
export function recordingFetch(handler: Handler | Response[]) {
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
		if (!Array.isArray(handler)) return handler(request, index);
		const response = handler[index];
		if (response === undefined) throw new Error(`no response queued for request ${index + 1}`);
		return response;
	};

	return { fetch, requests };
}

/** A JSON response */
export function json(body: unknown, init: { status?: number; headers?: Record<string, string> } = {}): Response {
	return new Response(JSON.stringify(body), {
		status: init.status ?? 200,
		headers: { "content-type": "application/json", ...init.headers },
	});
}

/** A captured response from `test/fixtures/responses/` */
export function fixture(name: string): Fixture {
	return readJSON(`responses/${name}.json`) as Fixture;
}

/** A captured response from `test/fixtures/responses/` as the `Response` the API sent */
export function fixtureResponse(name: string): Response {
	const { status, headers, body } = fixture(name);
	return new Response(JSON.stringify(body), { status, headers });
}

/** A webhook body from `test/fixtures/webhooks/`, as the stats.cc webhooks service sends it, unparsed */
export function webhookBody(name: string): string {
	return readFileSync(new URL(`fixtures/webhooks/${name}.json`, import.meta.url), "utf8");
}

/** A request the stats.cc webhooks service delivered, with the signing secret of the endpoint it went to */
export interface Delivery {
	secret: string;
	headers: Record<string, string>;
	body: string;
}

/** A delivery captured from the webhooks service, from `test/fixtures/webhooks/delivery-<event>.json` */
export function delivery(event: string): Delivery {
	return readJSON(`webhooks/delivery-${event}.json`) as Delivery;
}

/** Signs as Standard Webhooks specifies, with node:crypto rather than the SDK's own code */
export function signature(secret: string, id: string, timestamp: string, body: string): string {
	const key = Buffer.from(secret.replace(/^whsec_/, ""), "base64");
	return `v1,${createHmac("sha256", key).update(`${id}.${timestamp}.${body}`).digest("base64")}`;
}

/** A webhook request carrying a body from `test/fixtures/webhooks/`, signed at `timestamp` by every secret given */
export function signedRequest(name: string, secrets: string[], timestamp = Math.floor(Date.now() / 1000)) {
	const payload = webhookBody(name);
	const id = (JSON.parse(payload) as { id: string }).id;
	const signatures = secrets.map((secret) => signature(secret, id, String(timestamp), payload));
	return {
		payload,
		headers: {
			"content-type": "application/json",
			"webhook-id": id,
			"webhook-timestamp": String(timestamp),
			"webhook-signature": signatures.join(" "),
		},
	};
}

function readJSON(path: string): unknown {
	return JSON.parse(readFileSync(new URL(`fixtures/${path}`, import.meta.url), "utf8"));
}
