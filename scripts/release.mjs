#!/usr/bin/env node
// @ts-check
// Checks a release tag against the version the tagged package declares, so a release workflow publishes nothing when
// they disagree. Each package's tag is its prefix followed by the version, such as `typescript-v0.1.0`
//
//   node scripts/release.mjs <tag>   exit 1 unless the tag names its package's version
//   node scripts/release.mjs         print every package's version, exit 1 when one cannot be read
//
// The CLI's tag, `cli-v<version>`, is checked by cli/npm/stage.mjs with its npm packages. Runs on Node 20+ or Bun with
// no dependencies

import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("..", import.meta.url));

const PACKAGES = [
	{ prefix: "typescript-v", file: "packages/typescript/package.json", version: /^\t"version": "([^"]+)",$/m },
	{ prefix: "python-v", file: "packages/python/src/statscc/_version.py", version: /^__version__ = "([^"]+)"$/m },
	// the first top-level `version` in the manifest is the [package] table's
	{ prefix: "rust-v", file: "packages/rust/Cargo.toml", version: /^version = "([^"]+)"$/m },
	// a Go module in a subdirectory is released by a tag that starts with that directory
	{ prefix: "packages/go/v", file: "packages/go/client.go", version: /^const Version = "([^"]+)"$/m },
];

const argument = process.argv[2];

if (argument === undefined) {
	for (const pkg of PACKAGES) console.log(`${pkg.prefix}${await declaredVersion(pkg)}`);
} else {
	await check(argument);
}

/** Exits 1 unless `tag` names a package and the version that package declares */
async function check(tag) {
	const pkg = PACKAGES.find((candidate) => tag.startsWith(candidate.prefix));

	if (!pkg) {
		fail(`the tag ${tag} names no package: it should start with ${PACKAGES.map((p) => p.prefix).join(", ")}`);
	}

	const version = await declaredVersion(pkg);

	if (tag !== `${pkg.prefix}${version}`) {
		fail(`the tag ${tag} does not name ${pkg.file}'s version, which wants ${pkg.prefix}${version}`);
	}

	console.log(`the tag ${tag} names ${pkg.file}'s version`);
}

/** The version a package's file declares, or an exit when the file no longer holds one */
async function declaredVersion(pkg) {
	const version = pkg.version.exec(await readFile(join(ROOT, pkg.file), "utf8"))?.[1];

	if (!version) fail(`${pkg.file} declares no version`);

	return version;
}

/** @returns {never} */
function fail(message) {
	console.error(message);
	process.exit(1);
}
