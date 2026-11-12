// Compiles a CommonJS consumer against the `require` types of the built package.

import sdk = require("@stats-cc/sdk");

const client = new sdk.StatsCC({ apiKey: "scc_..." });
const profile: Promise<sdk.FullProfileEntity> = client.profiles.get("id");
const isAPIError = (error: unknown): error is sdk.APIError => error instanceof sdk.APIError;

export = { profile, isAPIError };
