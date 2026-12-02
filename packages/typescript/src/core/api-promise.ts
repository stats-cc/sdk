import type { APIResponse } from "./response.js";

/**
 * The promise every client method returns. Awaiting it gives the response body, and `withResponse()` gives the body
 * with the request id, rate-limit and quota state of that response
 */
export class APIPromise<T> extends Promise<T> {
	readonly #response: Promise<APIResponse<T>>;
	#data: Promise<T> | undefined;

	constructor(response: Promise<APIResponse<T>>) {
		// The base promise only makes an APIPromise a Promise to `instanceof` and to types. Every read of it goes
		// through the overridden `then`, `catch` and `finally`, which read the response instead
		super((resolve) => {
			resolve(undefined as T);
		});

		this.#response = response;
	}

	/** Resolves to the body together with what the response said about it */
	withResponse(): Promise<APIResponse<T>> {
		return this.#response;
	}

	override then<TResult1 = T, TResult2 = never>(
		onfulfilled?: ((value: T) => TResult1 | PromiseLike<TResult1>) | null,
		onrejected?: ((reason: unknown) => TResult2 | PromiseLike<TResult2>) | null,
	): Promise<TResult1 | TResult2> {
		return this.#body().then(onfulfilled, onrejected);
	}

	override catch<TResult = never>(
		onrejected?: ((reason: unknown) => TResult | PromiseLike<TResult>) | null,
	): Promise<T | TResult> {
		return this.#body().catch(onrejected);
	}

	override finally(onfinally?: (() => void) | null): Promise<T> {
		return this.#body().finally(onfinally);
	}

	#body(): Promise<T> {
		this.#data ??= this.#response.then((response) => response.data);
		return this.#data;
	}
}
