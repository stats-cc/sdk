#!/usr/bin/env node
// Mirrors `.agents/rules` and `.agents/skills` into `.claude/`, the copies Claude Code reads
//
//   node scripts/agents-sync.mjs           copy every changed file and delete every file the source no longer has
//   node scripts/agents-sync.mjs --check   write nothing, print the drift and exit 1 when there is any
//
// `.agents/` is the source. A file edited in `.claude/rules` or `.claude/skills` is overwritten by the next sync, and
// `--check` is how CI catches one. Runs on Node 20.12+ or Bun with no dependencies

import { mkdir, readdir, readFile, rm, writeFile } from "node:fs/promises";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const MIRRORS = [
	[".agents/rules", ".claude/rules"],
	[".agents/skills", ".claude/skills"],
];

const check = process.argv.includes("--check");
const drift = [];

for (const [source, target] of MIRRORS) {
	drift.push(...(await mirror(source, target)));
}

for (const line of drift) {
	console.log(line);
}

if (check && drift.length > 0) {
	console.error("the .claude copies differ from .agents, run `bun moon run repo:agents-sync`");
	process.exit(1);
}

/** Brings `target` in line with `source`, returning a line for every file that differed */
async function mirror(source, target) {
	const wanted = await readTree(join(ROOT, source));
	const present = await readTree(join(ROOT, target));
	const lines = [];

	for (const [path, bytes] of wanted) {
		if (present.get(path)?.equals(bytes)) continue;
		const destination = join(ROOT, target, path);
		lines.push(`copy ${target}/${path}`);
		if (!check) {
			await mkdir(dirname(destination), { recursive: true });
			await writeFile(destination, bytes);
		}
	}

	for (const path of present.keys()) {
		if (wanted.has(path)) continue;
		lines.push(`delete ${target}/${path}`);
		if (!check) await rm(join(ROOT, target, path));
	}

	return lines;
}

/** Every file under `dir` keyed by its `/`-separated path relative to `dir`, or none when `dir` is missing */
async function readTree(dir) {
	const files = new Map();
	const entries = await readdir(dir, { recursive: true, withFileTypes: true }).catch((error) => {
		if (error.code === "ENOENT") return [];
		throw error;
	});

	for (const entry of entries) {
		if (!entry.isFile()) continue;
		const path = join(entry.parentPath, entry.name);
		files.set(relative(dir, path).split("\\").join("/"), await readFile(path));
	}

	return files;
}
