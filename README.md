<p align="center"><img src="assets/banner.svg" alt="stats.cc"></p>

# stats.cc SDKs

Official SDKs and CLI for the [stats.cc](https://stats.cc) Rainbow Six Siege API. Every SDK is generated from the API's
OpenAPI document and wrapped in a hand-written client, so they all have the same operations, names, errors, retries,
pagination and webhook verification.

| Package                           | Install                                                       |
| --------------------------------- | ------------------------------------------------------------- |
| [TypeScript](packages/typescript) | `npm install @stats-cc/sdk`                                   |
| [Python](packages/python)         | `pip install statscc`                                         |
| [Rust](packages/rust)             | `cargo add statscc`                                           |
| [Go](packages/go)                 | `go get github.com/stats-cc/sdk/packages/go`                  |
| [The `stats` CLI](cli)            | `npm install -g @stats-cc/cli` or `cargo install statscc-cli` |

Each package's README covers its install, configuration, errors, pagination and webhooks.

## Quickstart

Get an API key from the [developer dashboard](https://developers.stats.cc). Secret and publishable keys both work.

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

`Nordwind` is a placeholder: replace it with a real player's username, or the lookup fails with `404 unknown_profile`.

When no key is passed, every SDK and the CLI read it from `STATSCC_API_KEY`, and the base URL from `STATSCC_BASE_URL`.

## Contributing

Issues and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains how to set up the repo, generate,
check and test a package, and what a pull request needs.

## License

[MIT](LICENSE)
