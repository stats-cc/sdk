// @ts-check
// Checks the repo scripts against the TypeScript package's style rules no linter covers, and with --fix repairs what
// needs no judgment
//
//   node scripts/style-check.mjs         exit 1 when any finding remains
//   node scripts/style-check.mjs --fix   delete trailing periods, add missing blank lines, then check

import { readdir, readFile, writeFile } from "node:fs/promises";
import { check, fix, MESSAGES } from "../packages/typescript/scripts/style.mjs";

const SCRIPTS = new URL("./", import.meta.url);

let count = 0;

for (const name of await scriptFiles()) {
	const path = `scripts/${name}`;
	const file = new URL(name, SCRIPTS);
	const original = await readFile(file, "utf8");
	const text = process.argv.includes("--fix") ? fix(original, path) : original;
	if (text !== original) await writeFile(file, text);

	for (const finding of check(text, path, { requireDocs: false })) {
		console.error(`${path}:${finding.line}: ${MESSAGES[finding.rule]}`);
		count++;
	}
}

if (count > 0) {
	console.error(`style check found ${count} problems`);
	process.exit(1);
}

/** Every script in this directory, sorted */
async function scriptFiles() {
	const entries = await readdir(SCRIPTS);
	return entries.filter((name) => /\.(?:mjs|cjs|js)$/.test(name)).toSorted();
}
