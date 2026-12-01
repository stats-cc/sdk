import type { APIPromise } from "../core/api-promise.js";
import { request, type RequestOptions, type RequestSpec, type Transport } from "../core/request.js";

/** Base of every resource: holds the client's transport */
export abstract class APIResource {
	readonly #transport: Transport;

	constructor(transport: Transport) {
		this.#transport = transport;
	}

	protected request<T>(spec: RequestSpec, options?: RequestOptions): APIPromise<T> {
		return request<T>(this.#transport, spec, options);
	}
}

/** Encodes one path parameter, so a `/`, `?` or space in it cannot change the route */
export function segment(value: string): string {
	return encodeURIComponent(value);
}
