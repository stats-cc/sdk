import { StatsCCError, WebhookVerificationError } from "../core/errors.js";
import type { WebhookEvent } from "./events.js";

const SECRET_PREFIX = "whsec_";
const INVALID_SECRET = "The webhook secret is not base64, after an optional `whsec_` prefix";
const DEFAULT_TOLERANCE_SECONDS = 300;

/** Request headers in any common shape: a `Headers`, or a record such as Node's `IncomingHttpHeaders` */
export type WebhookHeaders = Headers | Record<string, string | readonly string[] | undefined>;

/** What {@link verifyWebhook} and {@link verifyWebhookSignature} need */
export interface VerifyWebhookParams {
	/** The raw request body, exactly as received. A re-serialized object will not verify */
	payload: string | Uint8Array | ArrayBuffer;
	/** The request headers */
	headers: WebhookHeaders;
	/**
	 * The endpoint's signing secret, `whsec_...`. Pass several while rolling secrets: a request verifies when any
	 * signature matches any secret
	 */
	secret: string | readonly string[];
	/** Seconds the `webhook-timestamp` may differ from now in either direction. Defaults to 300 */
	tolerance?: number | undefined;
	/** The current time in milliseconds, for tests. Defaults to `Date.now()` */
	now?: number | undefined;
}

/**
 * Verifies a webhook request by the Standard Webhooks scheme and returns its event. Throws
 * {@link WebhookVerificationError} when a header is missing, the timestamp is outside the tolerance, no signature
 * matches, or the body is not JSON
 *
 * An event of a type this version does not know yet is returned as received rather than refused, so a `switch` on
 * `event.type` keeps a `default` branch
 */
export async function verifyWebhook(params: VerifyWebhookParams): Promise<WebhookEvent> {
	const body = await verifyWebhookSignature(params);

	try {
		// The body is signed by stats.cc, so its shape is the documented event's, unchecked like any response
		return JSON.parse(new TextDecoder().decode(body)) as WebhookEvent;
	} catch {
		throw new WebhookVerificationError("The webhook body is not JSON");
	}
}

/**
 * The checks of {@link verifyWebhook} without parsing the body: the headers, the timestamp and the signature. Resolves
 * to the raw body as bytes once they pass, for a receiver that parses or forwards the body itself
 */
export async function verifyWebhookSignature(params: VerifyWebhookParams): Promise<Uint8Array> {
	const secrets = typeof params.secret === "string" ? [params.secret] : params.secret;
	if (secrets.length === 0) throw new StatsCCError("Webhook verification needs at least one secret");
	const keys = secrets.map(secretKey);
	const body = toBytes(params.payload);
	const id = readHeader(params.headers, "webhook-id");
	const timestamp = readHeader(params.headers, "webhook-timestamp");
	const signatureHeader = readHeader(params.headers, "webhook-signature");
	if (id === null || timestamp === null || signatureHeader === null) {
		throw new WebhookVerificationError("Missing webhook-id, webhook-timestamp or webhook-signature header");
	}

	checkTimestamp(timestamp, params.tolerance ?? DEFAULT_TOLERANCE_SECONDS, params.now ?? Date.now());
	const signed = concat(new TextEncoder().encode(`${id}.${timestamp}.`), body);
	const signatures = signatureHeader.split(" ").flatMap((entry) => {
		const [version, value] = entry.split(",");
		return version === "v1" && value !== undefined && value !== "" ? [value] : [];
	});

	for (const key of keys) {
		const expected = await sign(key, signed);
		if (signatures.some((signature) => timingSafeEqual(signature, expected))) return body;
	}

	throw new WebhookVerificationError("No webhook signature matches the secret");
}

function readHeader(headers: WebhookHeaders, name: string): string | null {
	if (isHeaders(headers)) return headers.get(name);

	for (const [key, value] of Object.entries(headers)) {
		if (key.toLowerCase() !== name || value === undefined) continue;
		return typeof value === "string" ? value : value.join(" ");
	}

	return null;
}

/** Any `Headers`, including a framework's own implementation that is not the global class */
function isHeaders(headers: WebhookHeaders): headers is Headers {
	return "get" in headers && typeof headers.get === "function";
}

function checkTimestamp(value: string, tolerance: number, now: number): void {
	if (!/^\d+$/.test(value)) {
		throw new WebhookVerificationError("The webhook-timestamp header is not a Unix timestamp");
	}

	const drift = Number(value) - Math.floor(now / 1000);
	if (drift < -tolerance) throw new WebhookVerificationError("The webhook timestamp is too old");
	if (drift > tolerance) throw new WebhookVerificationError("The webhook timestamp is in the future");
}

/** Accepts the payload a JavaScript caller may hand over, refusing a parsed object that could never verify */
function toBytes(payload: unknown): Uint8Array {
	if (typeof payload === "string") return new TextEncoder().encode(payload);
	if (ArrayBuffer.isView(payload)) return new Uint8Array(payload.buffer, payload.byteOffset, payload.byteLength);
	if (payload instanceof ArrayBuffer) return new Uint8Array(payload);
	throw new StatsCCError("The webhook payload must be the raw body: a string, Uint8Array or ArrayBuffer");
}

function concat(head: Uint8Array, tail: Uint8Array): Uint8Array<ArrayBuffer> {
	const out = new Uint8Array(head.length + tail.length);
	out.set(head);
	out.set(tail, head.length);
	return out;
}

/** The HMAC key of a secret: the base64 after `whsec_`, the prefix being optional */
function secretKey(secret: string): Uint8Array<ArrayBuffer> {
	const encoded = secret.startsWith(SECRET_PREFIX) ? secret.slice(SECRET_PREFIX.length) : secret;
	let key: Uint8Array<ArrayBuffer>;

	try {
		key = Uint8Array.from(atob(encoded), (char) => char.charCodeAt(0));
	} catch {
		key = new Uint8Array();
	}

	if (key.length === 0) throw new StatsCCError(INVALID_SECRET);
	return key;
}

/** The base64 HMAC-SHA256 of `content` */
async function sign(key: Uint8Array<ArrayBuffer>, content: Uint8Array<ArrayBuffer>): Promise<string> {
	const cryptoKey = await crypto.subtle.importKey("raw", key, { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
	const signature = new Uint8Array(await crypto.subtle.sign("HMAC", cryptoKey, content));
	return btoa(String.fromCharCode(...signature));
}

/** Compares two strings in time that depends only on their length, so a forged signature learns nothing from timing */
function timingSafeEqual(a: string, b: string): boolean {
	if (a.length !== b.length) return false;
	let difference = 0;

	for (let index = 0; index < a.length; index++) {
		difference |= a.charCodeAt(index) ^ b.charCodeAt(index);
	}

	return difference === 0;
}
