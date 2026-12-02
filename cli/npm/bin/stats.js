#!/usr/bin/env node
// @ts-check
// Runs the `stats` binary from the platform package npm installed next to this one, passing the arguments, the
// standard streams and the exit status through

import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";

const platform = `${process.platform}-${process.arch}`;
const binary = process.platform === "win32" ? "stats.exe" : "stats";
const path = resolveBinary(`@stats-cc/cli-${platform}/bin/${binary}`);

const result = spawnSync(path, process.argv.slice(2), { stdio: "inherit" });

if (result.error) {
	console.error(`stats: could not run ${path}: ${result.error.message}`);
	process.exit(1);
}

if (result.signal) {
	process.kill(process.pid, result.signal);
}

process.exit(result.status ?? 1);

/** The installed binary's path, or an exit with what to do when npm skipped the platform package */
function resolveBinary(specifier) {
	try {
		return createRequire(import.meta.url).resolve(specifier);
	} catch {
		console.error(
			`stats: no prebuilt binary for ${platform}. Reinstall without --no-optional or --omit=optional, or build it ` +
				"with `cargo install statscc-cli`",
		);

		process.exit(1);
	}
}
