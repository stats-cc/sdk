// Stand-in responses read from the pinned OpenAPI document, so a test follows the document when it is refreshed

import { readFileSync } from "node:fs";

/** The parts of a JSON Schema the stand-ins are built from */
interface Schema {
	$ref?: string;
	example?: unknown;
	examples?: unknown[];
	enum?: unknown[];
	type?: string | string[];
	properties?: Record<string, Schema>;
	additionalProperties?: boolean | Schema;
	items?: Schema;
	allOf?: Schema[];
	oneOf?: Schema[];
	anyOf?: Schema[];
}

interface Operation {
	operationId: string;
	responses: Record<string, { content?: { "application/json"?: { example?: unknown; schema?: Schema } } }>;
}

interface Document {
	paths: Record<string, Record<string, Operation>>;
	components: { schemas: Record<string, Schema> };
}

/** An operation of the document, with the route it answers on */
export interface Route {
	operationId: string;
	method: string;
	path: string;
}

const DOCUMENT = JSON.parse(readFileSync(new URL("../../../openapi/siege.json", import.meta.url), "utf8")) as Document;

const MAX_DEPTH = 12;

/** Every operation the document describes */
export const ROUTES: Route[] = Object.entries(DOCUMENT.paths).flatMap(([path, item]) =>
	Object.entries(item).map(([method, described]) => ({ operationId: described.operationId, method, path })),
);

/**
 * The body the document gives for an operation's response: its example where it has one, as every error response
 * does, otherwise one built from the response's schema
 */
export function documentBody(operationId: string, status = "200"): unknown {
	const content = operation(operationId).responses[status]?.content?.["application/json"];
	if (content === undefined) throw new Error(`${operationId} documents no JSON body for ${status}`);
	if (content.example !== undefined) return content.example;
	if (content.schema === undefined) throw new Error(`${operationId} documents no schema for ${status}`);
	return fromSchema(content.schema, 0);
}

/** {@link documentBody} as the `Response` the API would send */
export function documentResponse(operationId: string, status = "200"): Response {
	return new Response(JSON.stringify(documentBody(operationId, status)), {
		status: Number(status),
		headers: { "content-type": "application/json" },
	});
}

/**
 * A `fetch` that answers each request with the documented body of the operation its method and path match, the way
 * the API would, and `204 No Content` for the one operation that documents no body
 */
export async function documentFetch(input: RequestInfo | URL, init: RequestInit = {}): Promise<Response> {
	const { pathname } = new URL(String(input));
	const method = (init.method ?? "GET").toLowerCase();
	const [route] = ROUTES.filter(
		(candidate) =>
			candidate.method === method &&
			new RegExp(`/siege${candidate.path.replace(/\{[^}]+\}/g, "[^/]+")}$`).test(pathname),
	).toSorted((a, b) => parameters(a.path) - parameters(b.path));

	if (route === undefined) throw new Error(`the document has no route for ${method} ${pathname}`);
	const content = operation(route.operationId).responses["200"]?.content;
	return content === undefined ? new Response(null, { status: 204 }) : documentResponse(route.operationId);
}

/**
 * {@link documentFetch} for page-numbered lists that run `totalPages` pages, each page numbered as the request asked,
 * so a walk over every page ends quickly
 */
export function pagedDocumentFetch(totalPages: number): typeof documentFetch {
	return async (input, init) => {
		const response = await documentFetch(input, init);
		const body: unknown = response.status === 204 ? undefined : await response.clone().json();
		if (typeof body !== "object" || body === null || !("pagination" in body)) return response;
		const page = Number(new URL(String(input)).searchParams.get("page") ?? "1");
		const pagination = Object.assign({}, body.pagination, { page, total_pages: totalPages });
		return new Response(JSON.stringify({ ...body, pagination }), {
			headers: { "content-type": "application/json" },
		});
	};
}

/** How many path parameters a route template has, so the most literal of several matching routes wins */
function parameters(path: string): number {
	return path.split("{").length - 1;
}

function operation(operationId: string): Operation {
	for (const item of Object.values(DOCUMENT.paths)) {
		for (const candidate of Object.values(item)) {
			if (candidate.operationId === operationId) return candidate;
		}
	}

	throw new Error(`the document has no operation ${operationId}`);
}

/**
 * A value matching `schema`: its example where it has one, as every slug, id and timestamp does, otherwise the first
 * enum value, every property of an object, one item of an array, and zero, false or an empty string for the rest
 */
function fromSchema(schema: Schema, depth: number): unknown {
	const example = schema.example ?? schema.examples?.[0];
	if (example !== undefined) return example;
	if (schema.$ref !== undefined) return fromSchema(resolve(schema.$ref), depth);
	if (depth > MAX_DEPTH) return null;
	if (schema.allOf) return Object.assign({}, ...schema.allOf.map((part) => fromSchema(part, depth)));
	const choices = (schema.oneOf ?? schema.anyOf)?.filter((choice) => choice.type !== "null");
	if (choices?.[0]) return fromSchema(choices[0], depth);
	if (schema.enum) return schema.enum[0];
	const type = Array.isArray(schema.type) ? schema.type.find((name) => name !== "null") : schema.type;
	if (type === "array") return schema.items ? [fromSchema(schema.items, depth + 1)] : [];
	if (type === "object" || schema.properties) return fromObject(schema, depth);
	if (type === "string") return "";
	if (type === "boolean") return false;
	return type === "integer" || type === "number" ? 0 : null;
}

function fromObject(schema: Schema, depth: number): Record<string, unknown> {
	const entries = Object.entries(schema.properties ?? {}).map(([key, value]) => [key, fromSchema(value, depth + 1)]);
	const values = typeof schema.additionalProperties === "object" ? schema.additionalProperties : undefined;
	if (entries.length === 0 && values !== undefined) entries.push(["example", fromSchema(values, depth + 1)]);
	return Object.fromEntries(entries);
}

function resolve(ref: string): Schema {
	const schema = DOCUMENT.components.schemas[ref.replace("#/components/schemas/", "")];
	if (schema === undefined) throw new Error(`the document does not define ${ref}`);
	return schema;
}
