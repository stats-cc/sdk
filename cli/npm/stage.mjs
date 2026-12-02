#!/usr/bin/env node
// @ts-check
// Builds the npm packages of the `stats` binary: `@stats-cc/cli`, which npm users install, and one package per platform
// holding that platform's binary, which `@stats-cc/cli` names as optional dependencies so npm fetches only the one that
// matches. The platform table below is the one list of release targets, and the release workflow reads it
//
//   node npm/stage.mjs check [tag]              exit 1 when package.json and cli/Cargo.toml disagree, or the tag does
//   node npm/stage.mjs matrix                   print the build matrix the release workflow runs, as JSON
//   node npm/stage.mjs stage <binaries> <out>   write every package to <out>, ready for `npm publish`
//
// <binaries> holds a `stats-<platform>` directory per platform with its built binary in it, as the workflow downloads
// them. Runs on Node 20+ or Bun with no dependencies

import { chmod, copyFile, mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const PLATFORMS = [
	{ name: "linux-x64", os: "linux", cpu: "x64", target: "x86_64-unknown-linux-musl", runner: "ubuntu-latest" },
	{
		name: "linux-arm64",
		os: "linux",
		cpu: "arm64",
		target: "aarch64-unknown-linux-musl",
		runner: "ubuntu-24.04-arm",
	},
	{ name: "darwin-x64", os: "darwin", cpu: "x64", target: "x86_64-apple-darwin", runner: "macos-latest" },
	{ name: "darwin-arm64", os: "darwin", cpu: "arm64", target: "aarch64-apple-darwin", runner: "macos-latest" },
	{ name: "win32-x64", os: "win32", cpu: "x64", target: "x86_64-pc-windows-msvc", runner: "windows-latest" },
];

const PACKAGE = fileURLToPath(new URL("./", import.meta.url));
const CLI = fileURLToPath(new URL("../", import.meta.url));
const COMMANDS = { check, matrix, stage };

const [commandName, ...args] = process.argv.slice(2);
const command = COMMANDS[commandName];

if (!command) {
	console.error("usage: node npm/stage.mjs <check [tag] | matrix | stage <binaries> <out>>");
	process.exit(2);
}

await command(...args);

/** Exits 1 when the npm package's version or optional dependencies drift from the crate, or `tag` names another version */
async function check(tag) {
	const version = await crateVersion();
	const main = await mainPackage();
	const problems = [];

	if (main.version !== version) {
		problems.push(`cli/npm/package.json is version ${main.version}, cli/Cargo.toml ${version}`);
	}

	const expected = Object.fromEntries(PLATFORMS.map((platform) => [packageName(platform), version]));
	if (JSON.stringify(sorted(main.optionalDependencies ?? {})) !== JSON.stringify(sorted(expected))) {
		problems.push(`cli/npm/package.json optionalDependencies should be ${JSON.stringify(sorted(expected))}`);
	}

	if (tag !== undefined && tag !== `cli-v${version}`) {
		problems.push(`the tag ${tag} does not name cli/Cargo.toml's version, which wants cli-v${version}`);
	}

	if (problems.length > 0) {
		for (const problem of problems) console.error(problem);
		process.exit(1);
	}

	console.log(`the npm packages are version ${version}, as cli/Cargo.toml is`);
}

/** Prints the release build matrix */
async function matrix() {
	console.log(JSON.stringify({ include: PLATFORMS }));
}

/** Writes each platform package with its binary, then the main package, under `out` */
async function stage(binaries, out) {
	if (!binaries || !out) {
		console.error("usage: node npm/stage.mjs stage <binaries> <out>");
		process.exit(2);
	}

	const main = await mainPackage();

	for (const platform of PLATFORMS) {
		const directory = join(out, `cli-${platform.name}`);
		const binary = platform.os === "win32" ? "stats.exe" : "stats";
		await mkdir(join(directory, "bin"), { recursive: true });
		await copyFile(join(binaries, `stats-${platform.name}`, binary), join(directory, "bin", binary));
		await chmod(join(directory, "bin", binary), 0o755);
		await copyFile(join(CLI, "LICENSE"), join(directory, "LICENSE"));
		await writeJson(join(directory, "package.json"), platformPackage(main, platform));
	}

	const directory = join(out, "cli");
	await mkdir(join(directory, "bin"), { recursive: true });
	await copyFile(join(PACKAGE, "bin", "stats.js"), join(directory, "bin", "stats.js"));
	await chmod(join(directory, "bin", "stats.js"), 0o755);
	await copyFile(join(PACKAGE, "README.md"), join(directory, "README.md"));
	await copyFile(join(CLI, "LICENSE"), join(directory, "LICENSE"));
	await writeJson(join(directory, "package.json"), main);
	console.log(`staged ${PLATFORMS.length + 1} packages of version ${main.version} in ${out}`);
}

/** A platform package: the main package's metadata, limited to one `os` and `cpu` so npm installs it only there */
function platformPackage(main, platform) {
	return {
		name: packageName(platform),
		version: main.version,
		description: `The stats command line's binary for ${platform.name}, installed by @stats-cc/cli`,
		homepage: main.homepage,
		bugs: main.bugs,
		license: main.license,
		repository: main.repository,
		os: [platform.os],
		cpu: [platform.cpu],
		files: ["bin", "LICENSE"],
	};
}

function packageName(platform) {
	return `@stats-cc/cli-${platform.name}`;
}

async function mainPackage() {
	return JSON.parse(await readFile(join(PACKAGE, "package.json"), "utf8"));
}

/** The `version` of cli/Cargo.toml's `[package]` table */
async function crateVersion() {
	const manifest = await readFile(join(CLI, "Cargo.toml"), "utf8");
	const table = /^\[package\]$([\s\S]*?)(?=^\[)/m.exec(manifest)?.[1] ?? "";
	const version = /^version = "([^"]+)"$/m.exec(table)?.[1];

	if (!version) {
		console.error("cli/Cargo.toml has no package version");
		process.exit(1);
	}

	return version;
}

function sorted(object) {
	return Object.fromEntries(Object.entries(object).toSorted(([a], [b]) => a.localeCompare(b)));
}

async function writeJson(path, value) {
	await writeFile(path, `${JSON.stringify(value, null, "\t")}\n`);
}
