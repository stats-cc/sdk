// @ts-check
// Checks the package against the style rules no linter covers, and with --fix repairs what needs no judgment
//
//   node scripts/style-check.mjs         exit 1 when any finding remains
//   node scripts/style-check.mjs --fix   delete trailing periods, add missing blank lines, then check

import { readdir, readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { check, fix, MESSAGES } from "./style.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const SOURCES = /\.(?:ts|cts|mts|mjs|cjs)$/;
const IGNORED = /^(?:node_modules|dist|src\/generated)(?:\/|$)/;

let count = 0;

for (const path of await sourceFiles()) {
	const file = new URL(path, new URL("..", import.meta.url));
	const original = await readFile(file, "utf8");
	const text = process.argv.includes("--fix") ? fix(original, path) : original;
	if (text !== original) await writeFile(file, text);

	for (const finding of check(text, path, { requireDocs: path.startsWith("src/") })) {
		console.error(`${path}:${finding.line}: ${MESSAGES[finding.rule]}`);
		count++;
	}
}

if (count > 0) {
	console.error(`style check found ${count} problems`);
	process.exit(1);
}

/** Every hand-written source file of the package, as a path relative to it with forward slashes */
async function sourceFiles() {
	const entries = await readdir(ROOT, { recursive: true });
	return entries
		.map((entry) => entry.replaceAll("\\", "/"))
		.filter((path) => SOURCES.test(path) && !IGNORED.test(path))
		.toSorted();
}
