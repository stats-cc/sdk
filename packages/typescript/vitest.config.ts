import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";

export default defineConfig({
	resolve: {
		// The README's samples import the package by name, and run against the source
		alias: { "@stats-cc/sdk": fileURLToPath(new URL("src/index.ts", import.meta.url)) },
	},
	test: {
		include: ["test/**/*.test.ts"],
		restoreMocks: true,
	},
});
