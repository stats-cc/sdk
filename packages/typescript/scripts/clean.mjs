// @ts-check
// Removes dist/ before a build, so no file of an older build ships
import { rm } from "node:fs/promises";

await rm(new URL("../dist", import.meta.url), { recursive: true, force: true });
