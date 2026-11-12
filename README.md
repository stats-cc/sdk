# stats.cc SDKs

Official SDKs and CLI for the [stats.cc](https://stats.cc) Rainbow Six Siege API. Each one is generated from the API's
OpenAPI document under a hand-written client, so they cover the same operations with the same names, errors, retries,
pagination and webhook verification.

| Package                           | Install                     | Status         |
| --------------------------------- | --------------------------- | -------------- |
| [TypeScript](packages/typescript) | `npm install @stats-cc/sdk` | in development |
| Python, `packages/python`         | `pip install statscc`       | planned        |
| Rust, `packages/rust`             | `cargo add statscc`         | planned        |
| The `stats` CLI, `cli`            | `cargo install statscc-cli` | planned        |

Nothing is published yet.

## Quickstart

```ts
import { StatsCC } from "@stats-cc/sdk";

const statscc = new StatsCC({ apiKey: process.env.STATSCC_API_KEY });
const profile = await statscc.profiles.getByUsername("ubi", "Beaulo");
```

Get an API key from the [developer dashboard](https://developers.stats.cc). Every SDK reads it from `STATSCC_API_KEY`
when none is passed.

## Layout

```
openapi/siege.json        the pinned public document every package is generated from
packages/typescript       @stats-cc/sdk: Node, browsers, Workers and other fetch runtimes
packages/python           statscc: sync and async clients
packages/rust             statscc: async, reqwest
cli                       the stats binary, on packages/rust
scripts/                  repo scripts, such as the OpenAPI refresh
```

Each package is self-contained: its own manifest, lockfile, README, license copy and workflow file in
`.github/workflows/<package>.yml`. See [CONTRIBUTING.md](CONTRIBUTING.md) for the conventions every SDK shares.

## License

[MIT](LICENSE)
