# stats.cc SDKs

Official SDKs and CLI for the [stats.cc](https://stats.cc) Rainbow Six Siege API. Each one is generated from the API's
OpenAPI document under a hand-written client, so they cover the same operations with the same names, errors, retries,
pagination and webhook verification.

| Package                           | Install, once published     | Status         |
| --------------------------------- | --------------------------- | -------------- |
| [TypeScript](packages/typescript) | `npm install @stats-cc/sdk` | in development |
| [Python](packages/python)         | `pip install statscc`       | in development |
| [Rust](packages/rust)             | `cargo add statscc`         | in development |
| [The `stats` CLI](cli)            | not decided yet             | in development |

Nothing is published yet, so none of these install lines work today. Until they do, each package's README says how to
build it from a checkout.

## Quickstart

```ts
import { StatsCC } from "@stats-cc/sdk";

const statscc = new StatsCC();
const profile = await statscc.profiles.getByUsername("ubi", "Beaulo");
```

```python
from statscc import StatsCC

client = StatsCC()
profile = client.profiles.get_by_username("ubi", "Beaulo")
```

```rust
let statscc = statscc::StatsCC::new()?;
let profile = statscc.profiles().get_by_username("ubi", "Beaulo").await?;
```

```sh
stats login
stats profiles get Beaulo --platform ubi
```

Get an API key from the [developer dashboard](https://developers.stats.cc). Every SDK and the CLI read it from
`STATSCC_API_KEY` when none is passed, and the base URL from `STATSCC_BASE_URL`.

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
