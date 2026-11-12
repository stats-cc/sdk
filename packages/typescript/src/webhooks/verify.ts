import { WebhookVerificationError } from "../core/errors.js";
import type { WebhookEvent } from "./events.js";

const SECRET_PREFIX = "whsec_";
const DEFAULT_TOLERANCE_SECONDS = 300;

/** Request headers in any common shape: a `Headers`, or a record such as Node's `IncomingHttpHeaders`. */
export type WebhookHeaders = Headers | Record<string, string | readonly string[] | undefined>;

/** What {@link verifyWebhook} needs. */
export interface VerifyWebhookParams {
	/** The raw request body, exactly as received. A re-serialized object will not verify. */
	payload: string | Uint8Array | ArrayBuffer;
	/** The request headers. */
	headers: WebhookHeaders;
	/**
	 * The endpoint's signing secret, `whsec_...`. Pass several while rolling secrets: a request verifies when any
	 * signature matches any secret.
	 */
	secret: string | readonly string[];
	/** Seconds the `webhook-timestamp` may differ from now in either direction. Defaults to 300. */
	tolerance?: number | undefined;
	/** The current time in milliseconds, for tests. Defaults to `Date.now()`. */
	now?: number | undefined;
}

/**
 * Verifies a webhook request by the Standard Webhooks scheme and returns its event. Throws
 * {@link WebhookVerificationError} when a header is missing, the timestamp is outside the tolerance, or no signature
 * matches.
 */
export async function verifyWebhook(params: VerifyWebhookParams): Promise<WebhookEvent> {
	const id = readHeader(params.headers, "webhook-id");
	const timestamp = readHeader(params.headers, "webhook-timestamp");
	const signatureHeader = readHeader(params.headers, "webhook-signature");
	if (id === null || timestamp === null || signatureHeader === null) {
		throw new WebhookVerificationError("Missing webhook-id, webhook-timestamp or webhook-signature header");
	}

	checkTimestamp(timestamp, params.tolerance ?? DEFAULT_TOLERANCE_SECONDS, params.now ?? Date.now());

	const body = toBytes(params.payload);
	const signed = concat(new TextEncoder().encode(`${id}.${timestamp}.`), body);
	const signatures = signatureHeader
		.split(" ")
		.map((entry) => entry.split(","))
		.filter(([version, value]) => version === "v1" && value !== undefined && value !== "")
		.map(([, value]) => value as string);

	const secrets = typeof params.secret === "string" ? [params.secret] : params.secret;
	if (secrets.length === 0) throw new TypeError("verifyWebhook needs at least one secret");

	for (const secret of secrets) {
		const expected = await sign(secretKey(secret), signed);
		if (signatures.some((signature) => timingSafeEqual(signature, expected))) {
			return parseEvent(body);
		}
	}
	throw new WebhookVerificationError("No webhook signature matches the secret");
}

function checkTimestamp(value: string, tolerance: number, now: number): void {
	if (!/^\d+$/.test(value)) {
		throw new WebhookVerificationError("The webhook-timestamp header is not a Unix timestamp");
	}
	const drift = Number(value) - Math.floor(now / 1000);
	if (drift < -tolerance) throw new WebhookVerificationError("The webhook timestamp is too old");
	if (drift > tolerance) throw new WebhookVerificationError("The webhook timestamp is in the future");
}

function readHeader(headers: WebhookHeaders, name: string): string | null {
	if (typeof (headers as Headers).get === "function") return (headers as Headers).get(name);
	for (const [key, value] of Object.entries(headers as Record<string, string | readonly string[] | undefined>)) {
		if (key.toLowerCase() !== name || value === undefined) continue;
		return typeof value === "string" ? value : value.join(" ");
	}
	return null;
}

function secretKey(secret: string): Uint8Array {
	const encoded = secret.startsWith(SECRET_PREFIX) ? secret.slice(SECRET_PREFIX.length) : secret;
	try {
		return Uint8Array.from(atob(encoded), (char) => char.charCodeAt(0));
	} catch {
		throw new TypeError("The webhook secret is not `whsec_` followed by base64");
	}
}

async function sign(key: Uint8Array, content: Uint8Array): Promise<string> {
	const cryptoKey = await crypto.subtle.importKey(
		"raw",
		key as Uint8Array<ArrayBuffer>,
		{ name: "HMAC", hash: "SHA-256" },
		false,
		["sign"],
	);
	const signature = new Uint8Array(await crypto.subtle.sign("HMAC", cryptoKey, content as Uint8Array<ArrayBuffer>));
	let binary = "";
	for (const byte of signature) binary += String.fromCharCode(byte);
	return btoa(binary);
}

/** Compares two strings in time that depends only on their length. */
function timingSafeEqual(a: string, b: string): boolean {
	if (a.length !== b.length) return false;
	let difference = 0;
	for (let index = 0; index < a.length; index++) difference |= a.charCodeAt(index) ^ b.charCodeAt(index);
	return difference === 0;
}

function toBytes(payload: VerifyWebhookParams["payload"]): Uint8Array {
	if (typeof payload === "string") return new TextEncoder().encode(payload);
	if (ArrayBuffer.isView(payload)) return new Uint8Array(payload.buffer, payload.byteOffset, payload.byteLength);
	if (payload instanceof ArrayBuffer) return new Uint8Array(payload);
	throw new TypeError("The webhook payload must be the raw body: a string, Uint8Array or ArrayBuffer");
}

function concat(a: Uint8Array, b: Uint8Array): Uint8Array {
	const out = new Uint8Array(a.length + b.length);
	out.set(a);
	out.set(b, a.length);
	return out;
}

function parseEvent(body: Uint8Array): WebhookEvent {
	try {
		return JSON.parse(new TextDecoder().decode(body)) as WebhookEvent;
	} catch {
		throw new WebhookVerificationError("The webhook body is not JSON");
	}
}
