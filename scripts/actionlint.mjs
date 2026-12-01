#!/usr/bin/env node
// Lints every workflow in `.github/workflows` with actionlint, which also runs shellcheck on each `run:` script.
//
// actionlint runs from its pinned image, so the only thing to install is Docker. Runs on Node 20+ or Bun with no
// dependencies.

import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(fileURLToPath(new URL("..", import.meta.url)));
const IMAGE = "rhysd/actionlint:1.7.12@sha256:b1934ee5f1c509618f2508e6eb47ee0d3520686341fec936f3b79331f9315667";

const result = spawnSync(
	"docker",
	["run", "--rm", "--mount", `type=bind,source=${ROOT},target=/repo`, "--workdir", "/repo", IMAGE, "-color"],
	{ stdio: "inherit" },
);

if (result.error) {
	console.error(`could not run docker: ${result.error.message}`);
	process.exit(1);
}
process.exit(result.status ?? 1);
