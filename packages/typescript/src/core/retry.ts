import { parseRetryAfterSeconds } from "./errors.js";

const INITIAL_DELAY_MS = 500;
const MAX_BACKOFF_MS = 8_000;

/**
 * Whether a failed response is worth retrying: a 429 other than `quota_exceeded`, which lasts until the quota resets,
 * or any 5xx.
 */
export function isRetryableStatus(status: number, kind: string | null): boolean {
	if (status === 429) return kind !== "quota_exceeded";
	return status >= 500;
}

/**
 * Milliseconds to wait before retry number `attempt` (from 1): `Retry-After` when the response sent one, otherwise
 * exponential backoff from 0.5 s to 8 s with jitter.
 */
export function retryDelayMs(attempt: number, headers: Headers | null, random: () => number = Math.random): number {
	if (headers !== null) {
		const retryAfter = parseRetryAfterSeconds(headers);
		if (retryAfter !== null) return retryAfter * 1000;
	}
	const backoff = Math.min(INITIAL_DELAY_MS * 2 ** (attempt - 1), MAX_BACKOFF_MS);
	return backoff * (1 - random() * 0.25);
}

/** Waits `ms`, rejecting with the signal's reason when it aborts first. */
export function sleep(ms: number, signal: AbortSignal | undefined): Promise<void> {
	return new Promise((resolve, reject) => {
		if (signal?.aborted) {
			reject(signal.reason);
			return;
		}
		const onAbort = () => {
			clearTimeout(timer);
			reject(signal?.reason);
		};
		const timer = setTimeout(() => {
			signal?.removeEventListener("abort", onAbort);
			resolve();
		}, ms);
		signal?.addEventListener("abort", onAbort, { once: true });
	});
}
