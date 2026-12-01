# stats

The command line for the [stats.cc](https://stats.cc) Rainbow Six Siege API. Look up profiles, matches, leaderboards
and items, manage the profiles subscribed to your webhooks, and receive webhooks on your machine while you build a
handler. Built on the [`statscc`](../packages/rust) crate.

## Install

```sh
cargo install statscc-cli
```

## Log in

```sh
stats login
```

`stats login` asks for an API key from the [developer dashboard](https://developers.stats.cc) and stores it in the
operating system's keychain: Keychain on macOS, Credential Manager on Windows, the Secret Service on Linux.
`stats logout` removes it.

In CI or a script, skip the keychain and set `STATSCC_API_KEY`, which takes precedence over a stored key. `--api-key`
overrides both for one command. `stats login --with-key < key.txt` stores a key read from standard input.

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

Ranked, y10s4
  rank  champion (5120 RP)
  peak  champion (5300 RP)
```

Every command prints a summary for people. `stats profiles get` shows the profile's rank in the season in progress,
which it reads from the API's config, a request that never counts against the quota. Add `--json` for the API's JSON, to pipe into `jq` or a script:

```sh
stats profiles get Nordwind --platform pc --json | jq .level
```

Lists page through the API for you up to `--limit`, and each page counts against your quota. When a response carries
quota state, the remaining quota is printed to standard error after the result.

## Webhooks

### Subscribe profiles

An endpoint receives events for the profiles subscribed to it. With a secret key holding the `webhooks` scope:

```sh
stats webhooks list
stats webhooks profiles add <webhook-id> <profile-id> [<profile-id>...]
stats webhooks profiles remove <webhook-id> <profile-id> [<profile-id>...]
stats webhooks profiles list <webhook-id>
```

`add` and `remove` take at most 100 ids at a time. A webhook id is `wh_` and a ULID, such as
`wh_01jcq7w8zk5m3n4p6r8t0v2x4z`, as `stats webhooks list` prints it. Anything else is refused with the reason:

```
$ stats webhooks profiles list 0193a1f2-0000-7000-8000-000000000001
error: 400 validation_failure: Validation failure (request id req_01jcq7w8zk5m3n4p6r8t0v2x4z)
  "path"."webhook_id": Value must be wh_ followed by a 26-character ULID
  hint: run `stats webhooks list` for your application's endpoint ids
```

### Receive webhooks locally

`stats webhooks listen` runs an HTTP server on your machine that verifies each request's signature, prints its event
and answers `204`. A request that fails verification gets `400`, and the reason is printed.

```sh
stats webhooks listen --secret whsec_... --port 4242
```

Point a tunnel at it, such as `cloudflared tunnel --url http://localhost:4242` or `ngrok http 4242`, set the tunnel's
URL on your endpoint in the developer dashboard, and send a test event from there:

```
Listening for webhooks on http://127.0.0.1:4242

2026-11-12T20:14:03Z  match.ended  evt_01jcq7w8zk5m3n4p6r8t0v2x4z
  match  7d1faf77-1b21-4ad3-b6df-3368e087a9f4
  mode   ranked-bomb on club-house, y10s4
  score  4-2
  profile f67508fb-fd32-414e-8c8c-e1dff7b2eb92 team 0: win 9/4, +24 RP
```

| Option        | Default                  |                                                                |
| ------------- | ------------------------ | -------------------------------------------------------------- |
| `--secret`    | `STATSCC_WEBHOOK_SECRET` | the endpoint's signing secret; repeat it while rolling secrets |
| `--port`      | `4242`                   | the port to listen on                                          |
| `--host`      | `127.0.0.1`              | the address to bind                                            |
| `--tolerance` | `300`                    | seconds a `webhook-timestamp` may be from now                  |
| `--json`      |                          | print each event's JSON instead of a summary                   |

## Errors

A failed command exits with status 1 and prints the API's `kind`, message and request id to standard error, with a
hint where there is one. Quote the request id when you contact support. A usage error exits with status 2.

```
$ stats profiles get 00000000-0000-0000-0000-000000000000
error: 404 unknown_profile: Profile not found (request id req_01jcq7w8zk5m3n4p6r8t0v2x4z)
```

A `403 profile_not_allowed` means the application is restricted to certain profiles and the command reached another. A
sandbox application always is: it reads only its test profiles, at most 5, added in the developer dashboard. Under any
such restriction `stats profiles search` finds only the listed profiles, and `stats matches recent` is refused.

## Development

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

The tests run the binary against a local server answering with the OpenAPI document's examples, and with responses
captured from the API under `tests/fixtures` for what the examples miss.

## License

MIT
