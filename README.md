# stats.cc SDKs

Official SDKs and CLI for the [stats.cc](https://stats.cc) Rainbow Six Siege API. Each one is generated from the API's
OpenAPI document under a hand-written client, so they cover the same operations with the same names, errors, retries,
pagination and webhook verification.

| Package                           | Install                                      |
| --------------------------------- | -------------------------------------------- |
| [TypeScript](packages/typescript) | `npm install @stats-cc/sdk`                  |
| [Python](packages/python)         | `pip install statscc`                        |
| [Rust](packages/rust)             | `cargo add statscc`                          |
| [Go](packages/go)                 | `go get github.com/stats-cc/sdk/packages/go` |
| [The `stats` CLI](cli)            | `cargo install statscc-cli`                  |

## Quickstart

```ts
import { StatsCC } from "@stats-cc/sdk";

const statscc = new StatsCC("scc_...");
const profile = await statscc.profiles.getByUsername("pc", "Nordwind");
```

```python
from statscc import StatsCC

client = StatsCC("scc_...")
profile = client.profiles.get_by_username("pc", "Nordwind")
```

```rust
let statscc = statscc::StatsCC::new("scc_...")?;
let profile = statscc.profiles().get_by_username("pc", "Nordwind").await?;
```

```go
client := statscc.NewClient("scc_...")
profile, err := client.Profiles.GetByUsername(ctx, "pc", "Nordwind", nil)
```

```sh
stats login
stats profiles get Nordwind --platform pc
```

Get an API key from the [developer dashboard](https://developers.stats.cc). A secret key and a publishable key both go
in the same place. Every SDK and the CLI read the key from `STATSCC_API_KEY` when none is passed, and the base URL from
`STATSCC_BASE_URL`.

## Layout

```
openapi/siege.json        the pinned public document every package is generated from
packages/typescript       @stats-cc/sdk: Node, browsers, Workers and other fetch runtimes
packages/python           statscc: sync and async clients
packages/rust             statscc: async, reqwest
packages/go               statscc: net/http, standard library only
cli                       the stats binary, on packages/rust
scripts/                  repo scripts, such as the OpenAPI refresh
.agents/                  rules and skills for coding agents, copied into .claude/
.config/                  the git hooks bun install sets up
```

Each package is self-contained: its own manifest, lockfile, README, license copy and workflow file in
`.github/workflows/<package>.yml`. See [CONTRIBUTING.md](CONTRIBUTING.md) for the conventions every SDK shares.

## License

[MIT](LICENSE)
