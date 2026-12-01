#!/usr/bin/env node
// Installs the git hooks under `.config/`, run by `bun install` through the root `postinstall`.
//
// Each hook goes in the hooks directory git reports, which a linked worktree shares with the main checkout. It runs
// the script of the same name in the checkout that commits, and passes in a checkout whose branch predates the script.
// Outside a git checkout, such as an unpacked archive, this does nothing. Runs on Node 20+ or Bun with no dependencies.

import { execFileSync } from "node:child_process";
import { chmod, mkdir, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const HOOKS = ["commit-msg"];

let hooksDir;
try {
	hooksDir = execFileSync("git", ["rev-parse", "--git-path", "hooks"], {
		cwd: ROOT,
		encoding: "utf8",
		stdio: ["ignore", "pipe", "ignore"],
	}).trim();
} catch {
	process.exit(0);
}

hooksDir = resolve(ROOT, hooksDir);
await mkdir(hooksDir, { recursive: true });

for (const hook of HOOKS) {
	const path = join(hooksDir, hook);
	await writeFile(path, `#!/bin/sh\n[ -f .config/${hook}.sh ] || exit 0\nexec sh .config/${hook}.sh "$@"\n`);
	await chmod(path, 0o755);
	console.log(`installed the ${hook} hook`);
}
