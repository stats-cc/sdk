#!/usr/bin/env node
// Keeps openapi/siege.json in step with the document the API serves
//
//   node scripts/openapi.mjs refresh [url]   write the served document to openapi/siege.json
//   node scripts/openapi.mjs check [url]     exit 1 when the pinned copy differs from the served one
//   node scripts/openapi.mjs validate        exit 1 when the pinned copy is not an OpenAPI 3 document
//
// The API serves one compact line with keys in the order its structs declare them. The pinned copy is that document
// re-serialized, so a refresh changes only the lines the API changed: object keys sorted at every depth, array order
// kept, two-space indent, one trailing newline. `check` compares the served document in that same form
//
// Runs on Node 20+ or Bun with no dependencies

import { readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const DEFAULT_URL = "https://api.stats.cc/siege/openapi.json";
const TARGET = fileURLToPath(new URL("../openapi/siege.json", import.meta.url));
const COMMANDS = { refresh, check, validate };

const [name, url = DEFAULT_URL] = process.argv.slice(2);
const command = COMMANDS[name];

if (!command) {
	console.error("usage: node scripts/openapi.mjs <refresh|check|validate> [url]");
	process.exit(2);
}

await command(url);

/** Writes the served document to the pinned copy when the two differ */
async function refresh(source) {
	const document = await fetchDocument(source);
	const served = serialize(document);
	if ((await readPinned()) === served) {
		console.log("openapi/siege.json is already current");
		return;
	}

	await writeFile(TARGET, served);
	const operations = Object.values(document.paths).flatMap((item) => Object.keys(item)).length;
	console.log(
		`openapi/siege.json updated from ${source}: ${Object.keys(document.paths).length} paths, ${operations} entries`,
	);

	console.log("Regenerate every package next: bun moon run :generate");
}

/** Exits 1 when the pinned copy differs from the served document */
async function check(source) {
	if ((await readPinned()) !== serialize(await fetchDocument(source))) {
		console.error(`openapi/siege.json differs from ${source}`);
		process.exit(1);
	}

	console.log(`openapi/siege.json matches ${source}`);
}

/** Exits 1 when the pinned copy is not an OpenAPI 3 document */
async function validate() {
	let document;
	try {
		document = JSON.parse(await readPinned());
	} catch (error) {
		console.error(`openapi/siege.json is not JSON: ${error.message}`);
		process.exit(1);
	}

	if (!isOpenApi3(document)) {
		console.error("openapi/siege.json is not an OpenAPI 3 document");
		process.exit(1);
	}

	console.log("openapi/siege.json is an OpenAPI 3 document");
}

/** The parsed document served at `source`, exiting 1 when it is not UTF-8 JSON holding an OpenAPI 3 document */
async function fetchDocument(source) {
	const response = await fetch(source, { headers: { accept: "application/json" } });
	if (!response.ok) {
		console.error(`GET ${source} answered ${response.status}`);
		process.exit(1);
	}

	let document;
	try {
		document = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(await response.arrayBuffer()));
	} catch (error) {
		console.error(`${source} is not UTF-8 JSON: ${error.message}`);
		process.exit(1);
	}

	if (!isOpenApi3(document)) {
		console.error(`${source} is not an OpenAPI 3 document`);
		process.exit(1);
	}

	return document;
}

function isOpenApi3(document) {
	return typeof document?.openapi === "string" && document.openapi.startsWith("3.") && Boolean(document.paths);
}

/** The pinned copy's text, or an empty string when there is none yet */
function readPinned() {
	return readFile(TARGET, "utf8").catch(() => "");
}

/** The document in the pinned form: keys sorted at every depth, two-space indent, one trailing newline */
function serialize(document) {
	return `${JSON.stringify(sortKeys(document), null, 2)}\n`;
}

/**
 * Rebuilds a JSON value with every object's keys in code-unit order. An integer key such as a status code is the
 * exception: a JavaScript object lists those first in numeric order, whatever order they were added in
 */
function sortKeys(value) {
	if (Array.isArray(value)) return value.map(sortKeys);
	if (value === null || typeof value !== "object") return value;
	return Object.fromEntries(
		Object.keys(value)
			.toSorted()
			.map((key) => [key, sortKeys(value[key])]),
	);
}
