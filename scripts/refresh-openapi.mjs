#!/usr/bin/env node
// Refreshes openapi/siege.json from a URL, keeping the bytes exactly as served.
//
//   node scripts/refresh-openapi.mjs [url]           write the document
//   node scripts/refresh-openapi.mjs [url] --check   exit 1 when the pinned copy differs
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
const bytes = new Uint8Array(await response.arrayBuffer());

let document;
try {
	document = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes));
} catch (error) {
	console.error(`${url} is not UTF-8 JSON: ${error.message}`);
	process.exit(1);
}
if (typeof document.openapi !== "string" || !document.openapi.startsWith("3.") || !document.paths) {
	console.error(`${url} is not an OpenAPI 3 document`);
	process.exit(1);
}

const current = await readFile(TARGET).catch(() => new Uint8Array());
const same = current.length === bytes.length && current.every((byte, index) => byte === bytes[index]);

if (check) {
	if (!same) {
		console.error(`openapi/siege.json differs from ${url}`);
		process.exit(1);
	}
	console.log(`openapi/siege.json matches ${url}`);
} else if (same) {
	console.log("openapi/siege.json is already current");
} else {
	await writeFile(TARGET, bytes);
	const operations = Object.values(document.paths).flatMap((item) => Object.keys(item)).length;
	console.log(
		`openapi/siege.json updated from ${url}: ${Object.keys(document.paths).length} paths, ${operations} entries`,
	);
	console.log("Regenerate each package's types next, such as `bun run generate` in packages/typescript");
}
