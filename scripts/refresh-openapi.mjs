#!/usr/bin/env node
// Refreshes openapi/siege.json from a URL.
//
//   node scripts/refresh-openapi.mjs [url]           write the document
//   node scripts/refresh-openapi.mjs [url] --check   exit 1 when the pinned copy differs
//
// The API serves one compact line with keys in the order its structs declare them. The pinned copy is that document
// re-serialized, so a refresh changes only the lines the API changed: object keys sorted at every depth, array order
// kept, two-space indent, one trailing newline. `--check` compares the served document in that same form.
//
// Runs on Node 20+ or Bun with no dependencies.

import { readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const DEFAULT_URL = "https://api.stats.cc/siege/openapi.json";
const TARGET = fileURLToPath(new URL("../openapi/siege.json", import.meta.url));

const args = process.argv.slice(2);
const check = args.includes("--check");
const url = args.find((arg) => !arg.startsWith("--")) ?? DEFAULT_URL;

const response = await fetch(url, { headers: { accept: "application/json" } });
if (!response.ok) {
	console.error(`GET ${url} answered ${response.status}`);
	process.exit(1);
}

let document;
try {
	document = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(await response.arrayBuffer()));
} catch (error) {
	console.error(`${url} is not UTF-8 JSON: ${error.message}`);
	process.exit(1);
}
if (typeof document.openapi !== "string" || !document.openapi.startsWith("3.") || !document.paths) {
	console.error(`${url} is not an OpenAPI 3 document`);
	process.exit(1);
}

const served = `${JSON.stringify(sortKeys(document), null, 2)}\n`;
const pinned = await readFile(TARGET, "utf8").catch(() => "");
const same = pinned === served;

if (check) {
	if (!same) {
		console.error(`openapi/siege.json differs from ${url}`);
		process.exit(1);
	}
	console.log(`openapi/siege.json matches ${url}`);
} else if (same) {
	console.log("openapi/siege.json is already current");
} else {
	await writeFile(TARGET, served);
	const operations = Object.values(document.paths).flatMap((item) => Object.keys(item)).length;
	console.log(
		`openapi/siege.json updated from ${url}: ${Object.keys(document.paths).length} paths, ${operations} entries`,
	);
	console.log("Regenerate each package's types next, such as `bun run generate` in packages/typescript");
}

/**
 * Rebuilds a JSON value with every object's keys in code-unit order. An integer key such as a status code is the
 * exception: a JavaScript object lists those first in numeric order, whatever order they were added in.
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
