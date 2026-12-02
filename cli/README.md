# stats

The command line for the [stats.cc](https://stats.cc) Rainbow Six Siege API. Look up profiles, matches, leaderboards and
items, manage your webhook subscriptions, and receive webhooks on your machine while you build a handler. Built on the
[`statscc`](../packages/rust) crate.

## Install

```sh
npm install --global @stats-cc/cli    # a prebuilt binary for Linux, macOS or Windows
cargo install statscc-cli             # or build it from source
```

## Log in

```sh
stats login
```

`stats login` asks for an API key from the [developer dashboard](https://developers.stats.cc) and keeps it in your
system's keychain. `stats logout` removes it.

- In CI or a script, set `STATSCC_API_KEY` instead. It wins over a stored key
- `--api-key` wins over both, for one command
- `stats login --with-key < key.txt` stores a key read from standard input

Every command that calls the API needs a key. `stats webhooks listen` does not.

## Look things up

```sh
stats profiles get f67508fb-fd32-414e-8c8c-e1dff7b2eb92
stats profiles get Nordwind --platform pc
stats profiles get nordwind --vanity
stats profiles search nordwind --platform pc --limit 5
stats profiles matches f67508fb-fd32-414e-8c8c-e1dff7b2eb92 --playlist ranked --limit 50
stats profiles update f67508fb-fd32-414e-8c8c-e1dff7b2eb92

stats matches get 7d1faf77-1b21-4ad3-b6df-3368e087a9f4
stats matches recent

stats leaderboards ranked --stat rp --platform pc --limit 100
stats leaderboards standard --stat kd --platform console

stats items search "black ice" --tag Y8S3,Y8S4 --tag rarity_legendary
stats items get c733b8f9-d464-1b93-ba92-765ed981ae5c
```

```
$ stats profiles get Nordwind --platform pc
Nordwind (pc)
  id         f67508fb-fd32-414e-8c8c-e1dff7b2eb92
  level      312
  headshots  61.5%

Ranked, Vital Signal
  rank  Champion I (5120 RP)
  peak  Champion I (5300 RP)
```

- Commands print a summary for people. Add `--json` for the API's JSON, to pipe into `jq` or a script
- Lists page through the API up to `--limit`, and each page counts against your quota
- When a response carries quota state, the quota left is printed to standard error after the result

## Config and slugs

The API names seasons, ranks, playlists and other game concepts by slug, such as `v7-champion-i` or `ranked`, and its
config says what each one means. A summary shows the name in place of the slug, reading the config at most once a run
and only when it needs it, as `stats profiles get` does for the season and ranks. Config never counts against your
quota. `--json` prints the slugs as the API sent them and reads no config. An option that takes a slug, such as
`--playlist` or `--platform`, takes it as the API spells it.

## Webhooks

### Subscribe profiles

An endpoint gets events for the profiles subscribed to it. With a secret key that has the `webhooks` scope:

```sh
stats webhooks list
stats webhooks profiles add <webhook-id> <profile-id> [<profile-id>...]
stats webhooks profiles remove <webhook-id> <profile-id> [<profile-id>...]
stats webhooks profiles list <webhook-id>
```

`add` and `remove` take up to 100 ids. A webhook id is `wh_` and a ULID, as `stats webhooks list` prints it:

```
$ stats webhooks profiles list 0193a1f2-0000-7000-8000-000000000001
error: 400 validation_failure: Validation failure (request id req_01jcq7w8zk5m3n4p6r8t0v2x4z)
  "path"."webhook_id": Value must be wh_ followed by a 26-character ULID
  hint: run `stats webhooks list` for your application's endpoint ids
```

### Receive webhooks locally

`stats webhooks listen` runs a local server that checks each request's signature and prints its event. A request that
fails the check gets `400`, and the reason is printed.

```sh
stats webhooks listen --secret whsec_... --port 4242
```

Point a tunnel at it, such as `cloudflared tunnel --url http://localhost:4242`, set the tunnel's URL on your endpoint in
the developer dashboard, and send a test event from there:

```
Listening for webhooks on http://127.0.0.1:4242

2026-11-12T20:14:03Z  match.ended  evt_01jcq7w8zk5m3n4p6r8t0v2x4z
  match  7d1faf77-1b21-4ad3-b6df-3368e087a9f4
  mode   ranked-bomb on club-house, y10s4
  score  4-2
  profile f67508fb-fd32-414e-8c8c-e1dff7b2eb92 team 0: win 9/4, +24 RP
```

| Option        | Default                  |                                                            |
| ------------- | ------------------------ | ---------------------------------------------------------- |
| `--secret`    | `STATSCC_WEBHOOK_SECRET` | the endpoint's signing secret, repeated while you roll one |
| `--port`      | `4242`                   | the port to listen on                                      |
| `--host`      | `127.0.0.1`              | the address to listen on                                   |
| `--tolerance` | `300`                    | seconds a `webhook-timestamp` may be from now              |
| `--json`      |                          | print each event's JSON instead of a summary               |

## Errors

A failed command exits with status 1 and prints the API's `kind`, message and request id, with a hint where there is
one. Quote the request id when you contact support. A usage error exits with status 2.

```
$ stats profiles get 00000000-0000-0000-0000-000000000000
error: 404 unknown_profile: Profile not found (request id req_01jcq7w8zk5m3n4p6r8t0v2x4z)
```

`403 profile_not_allowed` means the application is limited to certain profiles and the command reached another. A
sandbox application always is: it reads only its test profiles, at most 5, added in the developer dashboard. Under such
a limit, `stats profiles search` finds only those profiles, and `stats matches recent` is refused.

## Development

From the repo root:

| Job                 | Command                          |
| ------------------- | -------------------------------- |
| Run the tests       | `bun moon run cli:test`          |
| Format              | `bun moon run cli:fix`           |
| Every check CI runs | `bun moon run cli:check`         |
| A release build     | `bun moon run cli:release-build` |

The tests run the binary against a local server answering with the OpenAPI document's examples, and with real responses
captured under `tests/fixtures`.

### Releasing

The CLI ships as the `statscc-cli` crate and as `@stats-cc/cli` on npm, which installs one of five platform packages,
such as `@stats-cc/cli-linux-x64`, each holding a prebuilt binary. The list of platforms is in `npm/stage.mjs`.

1. Set the new version in `Cargo.toml` and in `npm/package.json`, its `optionalDependencies` included. The `statscc`
   version the CLI depends on must already be on crates.io
2. Merge that, then tag the merge commit `cli-v<version>` and push the tag

The tag runs `.github/workflows/cli-release.yml`. It checks the tag against the version, builds the binaries, publishes
the crate and the npm packages, and attaches the binaries to a GitHub release.

## License

MIT
