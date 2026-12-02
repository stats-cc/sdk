import { readdirSync, readFileSync } from "node:fs";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";
import { documentFetch } from "./document.js";
import { fixtureResponse, signedRequest } from "./helpers.js";

const README = readFileSync(new URL("../README.md", import.meta.url), "utf8").replaceAll("\r\n", "\n");
const SAMPLES = new URL("readme/", import.meta.url);

/** The text of every module in `test/readme/`, by file name */
const MODULES = new Map(
	readdirSync(SAMPLES).map((name) => [name, readFileSync(new URL(name, SAMPLES), "utf8").replaceAll("\r\n", "\n")]),
);

/** The runtime's own fetch, kept for the request the Express test sends over the network */
const networkFetch = globalThis.fetch;

const logs: string[] = [];

/** Answers as the document does, except the config route, which serves the config captured from production */
async function readmeFetch(input: RequestInfo | URL, init?: RequestInit): Promise<Response> {
	const config = new URL(String(input)).pathname.endsWith("/v2/config");
	return config ? fixtureResponse("config") : documentFetch(input, init);
}

beforeAll(() => {
	vi.stubGlobal("fetch", readmeFetch);
	vi.stubGlobal("console", { ...console, log: (...values: unknown[]) => logs.push(values.map(String).join(" ")) });
});

afterAll(() => {
	vi.unstubAllGlobals();
});

describe("README", () => {
	it("holds no TypeScript sample that a module in test/readme does not hold verbatim", () => {
		const samples = [...README.matchAll(/```ts\n([\s\S]*?)```/g)].map((match) => match[1] ?? "");
		expect(samples.length).toBeGreaterThan(0);

		for (const sample of samples) {
			const holders = [...MODULES].filter(([, text]) => text.includes(sample)).map(([name]) => name);
			expect(holders, `no module in test/readme holds this sample:\n${sample}`).not.toEqual([]);
		}
	});

	it.each([
		["quickstart", () => import("./readme/quickstart.js")],
		["configuration", () => import("./readme/configuration.js")],
		["cached config", () => import("./readme/config-cached.js")],
		["background config refresh", () => import("./readme/config-background.js")],
		["per-request options", () => import("./readme/per-request-options.js")],
		["rate limits and quota", () => import("./readme/rate-limits.js")],
		["pagination", () => import("./readme/pagination.js")],
		["subscribing profiles", () => import("./readme/webhooks-subscribing.js")],
	])("runs the %s sample against the documented responses", async (_, run) => {
		logs.length = 0;
		await run();
		expect(logs).toMatchSnapshot();
	});

	it("runs the errors sample to the branch of the error it throws", async () => {
		logs.length = 0;
		await import("./readme/errors.js");
		expect(logs).toEqual(["retry in null seconds"]);
	});

	it("runs the signature and secret roll samples on a request signed with both secrets", async () => {
		logs.length = 0;
		await import("./readme/webhooks-signature.js");
		expect(logs).toEqual(["true"]);
	});

	it("runs the Workers receiver, refusing a request it cannot verify", async () => {
		const { default: worker } = await import("./readme/webhooks-workers.js");
		const secret = "whsec_c21va2Utc2VjcmV0LXJlYWRtZS13b3JrZXJz";
		const env = { STATSCC_WEBHOOK_SECRET: secret };
		const { payload, headers } = signedRequest("profile-updated", [secret]);
		const request = (signedHeaders: Record<string, string>) =>
			new Request("https://example.com/webhooks", { method: "POST", body: payload, headers: signedHeaders });

		expect((await worker.fetch(request(headers), env)).status).toBe(204);
		expect((await worker.fetch(request({ ...headers, "webhook-signature": "v1,AAAA" }), env)).status).toBe(400);
	});

	it("serves the Express receiver, verifying the raw body", async () => {
		const { app, config, handled } = await import("./readme/webhooks-express.js");
		const server = app.listen(0, "127.0.0.1");
		await new Promise((resolve) => server.once("listening", resolve));

		try {
			const address = server.address();
			if (address === null || typeof address === "string") throw new Error("the server has no port");
			const { payload, headers } = signedRequest("match-ended", [config.webhookSecret]);
			const response = await networkFetch(`http://127.0.0.1:${address.port}/webhooks/statscc`, {
				method: "POST",
				body: payload,
				headers,
			});

			expect(response.status).toBe(204);
			expect(handled.map((event) => event.type)).toEqual(["match.ended"]);
		} finally {
			server.close();
		}
	});
});
