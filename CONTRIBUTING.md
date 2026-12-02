# Contributing

Thanks for helping. This page covers setup, the commands for each package, how the OpenAPI document is kept current and
what a pull request needs. Everything here is tracked in this repo's GitHub issues and pull requests.

## The repo

```
openapi/siege.json        the API's OpenAPI document, which every package is generated from
openapi/slugs.json        which fields and parameters carry each kind of config slug, read by every generator
packages/typescript       @stats-cc/sdk, for Node, browsers, Workers and other fetch runtimes
packages/python           statscc, sync and async clients on httpx and pydantic
packages/rust             statscc, async on reqwest, with its generator in codegen/
packages/go               statscc, on net/http and the standard library, with its generator in codegen/
cli                       statscc-cli, the stats binary, built on packages/rust
scripts/                  the repo's own scripts, such as the OpenAPI refresh
docs/conventions.md       the names and behavior every SDK shares
.agents/rules/            the code style and testing rules, copied into .claude/ for coding agents
```

Every command runs through [moon](https://moonrepo.dev), as `bun moon run <project>:<task>`. The projects are `repo`
(the root), `typescript`, `python`, `rust`, `cli` and `go`. CI runs the same tasks.

## Setup

Install [bun](https://bun.sh) 1.4.2 and Node 20.12 or newer (with [proto](https://moonrepo.dev/proto), `.prototools`
picks it), then, at the root:

```sh
bun install
```

That installs moon, oxfmt and oxlint. The commit-msg hook is installed the first time you run a moon task. For the repo
checks you also need [typos](https://github.com/crate-ci/typos) 1.50.2 and Docker, which runs actionlint.

Then install the toolchain of the package you work on:

| Package    | Toolchain                                                                                                                     |
| ---------- | ----------------------------------------------------------------------------------------------------------------------------- |
| TypeScript | Node 22.12 or newer to run the tests. The package itself supports Node 20                                                     |
| Python     | [uv](https://docs.astral.sh/uv/) 0.13.7, which installs Python. The package supports Python 3.11 to 3.15                      |
| Rust, CLI  | stable Rust with rustfmt and clippy, and Rust 1.88 for `rust:msrv`                                                            |
| Go         | Go 1.25 or newer (the module supports 1.23, the generator needs 1.25), and [golangci-lint](https://golangci-lint.run) v2.15.0 |

On Windows, moon runs tasks in Bash, so the Bash that Git for Windows installs must be on `PATH`.

## Commands

| Job                                   | Command                                                   |
| ------------------------------------- | --------------------------------------------------------- |
| Install a package's dependencies      | `bun moon run typescript:setup` or `python:setup`         |
| Regenerate a package's types          | `bun moon run <package>:generate`, or `:generate` for all |
| Check the generated types are current | `bun moon run <package>:generate-check`                   |
| Run the tests                         | `bun moon run <package>:test`                             |
| Fix formatting and simple lint        | `bun moon run repo:fix <package>:fix`                     |
| Run every check CI runs               | `bun moon run repo:check <package>:check`                 |

`repo:fix` syncs the agent files and formats Markdown, JSON, YAML and the TypeScript package with oxfmt. `repo:check`
checks formatting, the scripts, spelling, the agent files, the workflows and the OpenAPI files.
`bun moon tasks <project>` lists every task with what it does. A few worth knowing:

- `rust:msrv` builds the `statscc` crate on Rust 1.88, and `go:test` runs the Go tests without the race detector
- `go:test-race` needs cgo and a C compiler. On Windows, run it in Docker from the repo root instead:
  `docker run --rm -v "$PWD:/src" -w /src/packages/go golang:1.27 go test -race ./...`
- moon caches a passing task until its inputs change. Add `--force` to run it again anyway

## The OpenAPI document

`openapi/siege.json` is the document the API serves at `https://api.stats.cc/siege/openapi.json`, with object keys
sorted at every depth so a refresh changes only the lines the API changed. Only the refresh script writes it: never edit
or reformat it by hand.

| Job                                                        | Command                                      |
| ---------------------------------------------------------- | -------------------------------------------- |
| Refresh the document and regenerate every package          | `bun moon run repo:openapi-update`           |
| Refresh the document only                                  | `bun moon run repo:openapi-refresh`          |
| Refresh it from another deployment, such as a local server | `bun moon run repo:openapi-refresh -- <url>` |
| Check whether the pinned copy matches production           | `bun moon run repo:openapi-check`            |
| Check `openapi/slugs.json` against the document            | `bun moon run repo:openapi-slugs-check`      |

The `openapi` workflow runs every day. When production serves a different document, it opens a pull request on the
`chore/openapi-refresh` branch with the refreshed document and every package regenerated. It fails instead when
`openapi/slugs.json` names a field the new document dropped. Generation cannot write a new operation's method, tests or
docs, so add those to that pull request by hand.

The document does not describe the webhook requests stats.cc sends, so the webhook event types are the one set of types
written by hand. Each package's tests verify real captured deliveries against them.

## Adding an endpoint

An endpoint lands in the API first, then in every SDK.

1. Once the route is deployed, run `bun moon run repo:openapi-update`. Commit the document and the generated files
   together, as one `chore(repo)` commit
2. Write the method in each SDK, in the resource file for the operation's tag, named as
   [the conventions](docs/conventions.md) say, with path parameters positional and the generated types:
   `src/resources/<tag>.ts` in TypeScript, `src/statscc/resources/<tag>.py` (sync and async) in Python,
   `src/resources/<tag>.rs` in Rust and `<tag>.go` in Go. A list operation also gets the iterator its pagination style
   calls for
3. Test it in the package's resource tests: serve the document's example for the operation, then check the request the
   client sent and the value it returned. The [testing rules](.agents/rules/testing.md) say when to capture a real
   response instead
4. Document it in each package README's Resources section and in the methods table in
   [docs/conventions.md](docs/conventions.md). If the CLI should have it, add the command in `cli/` with a test and a
   line in its README
5. Commit each package on its own, such as `feat(python): add profiles.list_teammates`

## Adding a package

A new language adds `packages/<language>/` (with its manifest, lockfile, README, a copy of `LICENSE` and a `moon.yml`
with the same task names as the others), a `.github/workflows/<language>.yml` that calls its moon tasks, a
`.github/workflows/<language>-release.yml` with its tag in `scripts/release.mjs`, its style rules in
`.agents/rules/<language>-style.md`, its project in `.moon/workspace.yml`, and its name as a commit scope in
`.config/commit-msg.sh`.

## Code style and tests

- Each language's style rules: [TypeScript](.agents/rules/typescript-style.md), [Python](.agents/rules/python-style.md),
  [Rust](.agents/rules/rust-style.md), [Go](.agents/rules/go-style.md). The JavaScript in `scripts/` follows the
  TypeScript rules
- [Testing](.agents/rules/testing.md): tests run the real client against a local server or the client's own transport,
  using the document's examples and captured real responses, never mocks of the client's own code
- [Config cache and typed slugs](.agents/rules/sdk-config.md), the design every SDK implements the same way
- Generated code is never edited by hand. Change the generator or the document, then regenerate

## Commits and pull requests

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/), as one line:
`type(scope): description`.

- `type` is one of `feat`, `fix`, `refactor`, `docs`, `test`, `chore`, `perf` or `style`
- `scope` is the package, `typescript`, `python`, `rust`, `cli` or `go`, or `repo` for anything at the root
- the description starts lowercase and has no trailing period, and there is no body

The commit-msg hook checks this. Open a pull request against `main`, with `Fixes #<issue>` in its description when it
closes an issue. It merges once every check in `repo.yml` and the changed packages' workflows passes.

## Releasing

Each package is released on its own, by pushing a tag that names the package and its new version. The tag's workflow
checks that the tag names the version the package declares and runs the package's checks, and only then publishes, from
the `release` environment, through the registry's trusted publishing, so the repo stores no registry token. A workflow
that fails partway can be rerun: it skips whatever is already published.

| Package    | Version in                                  | Tag                      | Workflow                 | Publishes to                                                                               |
| ---------- | ------------------------------------------- | ------------------------ | ------------------------ | ------------------------------------------------------------------------------------------ |
| TypeScript | `packages/typescript/package.json`          | `typescript-v<version>`  | `typescript-release.yml` | npm, as `@stats-cc/sdk`, with provenance                                                   |
| Python     | `packages/python/src/statscc/_version.py`   | `python-v<version>`      | `python-release.yml`     | PyPI, as `statscc`                                                                         |
| Rust       | `packages/rust/Cargo.toml`                  | `rust-v<version>`        | `rust-release.yml`       | crates.io, as `statscc`                                                                    |
| Go         | `packages/go/client.go`'s `Version`         | `packages/go/v<version>` | `go-release.yml`         | nothing: the tag is the release                                                            |
| CLI        | `cli/Cargo.toml` and `cli/npm/package.json` | `cli-v<version>`         | `cli-release.yml`        | crates.io as `statscc-cli`, npm as `@stats-cc/cli`, and a GitHub release with the binaries |

To release a package:

1. Set the new version everywhere the table lists for it. The TypeScript version is also in `src/version.ts`, and a test
   keeps the two equal. For the CLI, `bun moon run cli:npm-check` says which npm versions to change
2. Merge that change to `main` in a pull request, such as `chore(python): release 0.2.0`
3. Tag the merged commit and push the tag, such as `git tag python-v0.2.0 && git push origin python-v0.2.0`
4. Watch the workflow in the Actions tab. If it stops on the version check, the tag is wrong: delete it, fix the version
   or the tag, and tag again

Release the Rust SDK before a CLI that needs its new version: the CLI's crate depends on `statscc` from crates.io, and
`cli-release.yml` stops at its checks until that version is there. A Go release cannot be taken back once the module
proxy has fetched it, so if `go-release.yml` fails, delete the tag right away, fix the cause and release the next
version.
