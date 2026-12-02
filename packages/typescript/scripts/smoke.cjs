// Runs the built CommonJS package on a stub fetch
const assert = require("node:assert/strict");
const { StatsCC, APIError, VERSION } = require("@stats-cc/sdk");

(async () => {
	const client = new StatsCC(undefined, {
		fetch: async () =>
			new Response(JSON.stringify({ seasons: {} }), { headers: { "content-type": "application/json" } }),
	});

	assert.deepEqual(await client.config.get(), { seasons: {} });
	assert.equal(typeof APIError, "function");
	assert.match(VERSION, /^\d+\.\d+\.\d+/);
	console.log("cjs smoke ok");
})().catch((error) => {
	console.error(error);
	process.exit(1);
});
