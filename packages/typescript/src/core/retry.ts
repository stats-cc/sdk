import { APIConnectionError, APIError, type StatsCCError } from "./errors.js";
import { parseRetryAfterSeconds } from "./response.js";

const INITIAL_BACKOFF_MS = 500;
const MAX_BACKOFF_MS = 8_000;

/** How far the client goes retrying a request */
export interface RetryPolicy {
	maxRetries: number;
	/** The longest `Retry-After`, in milliseconds, worth waiting out */
	maxRetryDelay: number;
}

/**
 * Milliseconds to wait before retrying a failed attempt, or `null` when the failure is final. `retries` is how many
 * retries came before it
 *
 * A connection failure, a timeout, a 5xx and a `429 rate_limited` are retried while retries remain. A response's
 * `Retry-After` sets the wait, and one longer than `maxRetryDelay` makes the failure final. Without it the wait backs
 * off exponentially. `429 quota_exceeded` is final, since the quota lasts until its window resets
 */
export function retryDelayMs(
	error: StatsCCError,
	retries: number,
	policy: RetryPolicy,
	random: () => number = Math.random,
): number | null {
	if (retries >= policy.maxRetries) return null;
	if (error instanceof APIError) {
		if (!isRetryableStatus(error.status, error.kind)) return null;
		const retryAfter = parseRetryAfterSeconds(error.headers);
		if (retryAfter !== null) return retryAfter * 1000 <= policy.maxRetryDelay ? retryAfter * 1000 : null;
	} else if (!(error instanceof APIConnectionError)) {
		return null;
	}

	return backoffMs(retries + 1, random);
}

/** Whether a response with this status and kind is worth retrying */
function isRetryableStatus(status: number, kind: string): boolean {
	if (status === 429) return kind !== "quota_exceeded";
	return status >= 500;
}

/** Exponential backoff for retry number `retry`, from 1: 0.5 s doubling to at most 8 s, jittered down by up to a quarter */
export function backoffMs(retry: number, random: () => number = Math.random): number {
	const backoff = Math.min(INITIAL_BACKOFF_MS * 2 ** (retry - 1), MAX_BACKOFF_MS);
	return backoff * (1 - random() * 0.25);
}

/** Waits `ms`, rejecting with the signal's reason when it aborts first */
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
