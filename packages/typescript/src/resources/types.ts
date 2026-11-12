import type { operations } from "../generated/siege.js";

/** An operation id from the OpenAPI document. */
export type OperationId = keyof operations;

/** The query parameters an operation takes. */
export type QueryOf<K extends OperationId> = NonNullable<operations[K]["parameters"]["query"]>;

/** The JSON body an operation takes. */
export type BodyOf<K extends OperationId> = operations[K] extends {
	requestBody: { content: { "application/json": infer B } };
}
	? B
	: never;

/** The JSON body of an operation's 200 response. */
export type ResponseOf<K extends OperationId> = operations[K]["responses"] extends {
	200: { content: { "application/json": infer R } };
}
	? R
	: undefined;
