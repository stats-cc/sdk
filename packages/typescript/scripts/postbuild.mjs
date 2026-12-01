// @ts-check
// Marks each build's module format, so Node reads dist/esm as ESM and dist/cjs as CommonJS
import { writeFile } from "node:fs/promises";

await writeFile(new URL("../dist/esm/package.json", import.meta.url), `${JSON.stringify({ type: "module" })}\n`);
await writeFile(new URL("../dist/cjs/package.json", import.meta.url), `${JSON.stringify({ type: "commonjs" })}\n`);
