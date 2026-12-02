# AGENTS.md

Guidance for coding agents in the stats.cc SDK repo.

## Project

The official SDKs and CLI for the stats.cc Rainbow Six Siege API. Each SDK is a hand-written client over types generated
from the API's OpenAPI document, pinned at `openapi/siege.json`, so every SDK covers the same operations with the same
names, errors, retries, pagination and webhook verification. `CONTRIBUTING.md` holds the setup, the steps to add an
endpoint and the conventions every SDK shares. The API itself lives in `../stats-cc-backend`, and its developer platform
decisions in that repo's `docs/planning/developer-platform/SPEC.md`.

## Layout

| Path                  | Contents                                                                          |
| --------------------- | --------------------------------------------------------------------------------- |
| `openapi/siege.json`  | the pinned document every package is generated from, written only by its script   |
| `packages/typescript` | `@stats-cc/sdk`, for Node, browsers, Workers and other fetch runtimes             |
| `packages/python`     | `statscc`, sync and async clients on httpx and pydantic                           |
| `packages/rust`       | `statscc`, async on reqwest, with its generator in `codegen/`                     |
| `packages/go`         | `statscc`, on net/http and the standard library, with its generator in `codegen/` |
| `cli`                 | `statscc-cli`, the `stats` binary, on `packages/rust`                             |
| `scripts/`            | repo scripts: the OpenAPI refresh, the agent file sync, the hooks, actionlint     |
| `.agents/`            | the rules and skills for coding agents, the source of the `.claude/` copies       |
| `.config/`            | the git hooks `bun install` sets up                                               |

Each package is self-contained: its own manifest, lockfile, README, copy of `LICENSE`, lint, format and test setup, and
its own workflow at `.github/workflows/<package>.yml`, path-filtered to its directory, `openapi/**` and itself. The root
holds only what every package shares.

## Commands

The root needs bun, and each package only its own toolchain, run from its directory. `CONTRIBUTING.md`'s Setup section
lists every package's setup, generate, test, fix and check commands, and each package's workflow in `.github/workflows/`
is the source of truth for the exact steps, versions and matrices CI runs.

```bash
bun install          # also installs the commit-msg hook
bun run fix          # agents:sync, then format
bun run check        # format:check, lint, typos:check, agents:check, actionlint:check

# the pinned document, then regenerate every package
bun run openapi:refresh
```

| Package    | Directory             | Generate                            | Before handing back                 |
| ---------- | --------------------- | ----------------------------------- | ----------------------------------- |
| TypeScript | `packages/typescript` | `bun run generate`                  | `bun run check`                     |
| Python     | `packages/python`     | `uv run python scripts/generate.py` | the `uv run` steps in `python.yml`  |
| Rust       | `packages/rust`       | `cargo generate`                    | the `sdk` job's steps in `rust.yml` |
| CLI        | `cli`                 | none                                | the `cli` job's steps in `rust.yml` |
| Go         | `packages/go`         | `go generate`                       | the `check` job's steps in `go.yml` |

Every generator takes `--check`, which fails when the committed output is stale. In TypeScript, `bun run lint` runs
oxlint, both `tsc` projects and the style check, and `bun run style-check -- --fix` repairs what needs no judgment, such
as a trailing period or a missing blank line. In Python, the steps after `uv sync --locked` are
`uv run python scripts/generate.py --check`, `uv run ruff check`, `uv run ruff format --check`, `uv run mypy`,
`uv run pyright` and `uv run pytest`. In Rust, `cargo test` in `packages/rust` also compiles the README's samples, and
`cargo +1.88 check --package statscc --locked` is the minimum version check the `msrv` job runs. In Go, the `check` job
runs these from `packages/go`, where `gofmt -l .` must print nothing:

```bash
go run -C codegen . --check && gofmt -l . && go vet ./... && (cd codegen && go vet ./...)
golangci-lint run && (cd codegen && golangci-lint run) && go test -race ./...
```

## Tests

The full rules are in `.agents/rules/testing.md`. Unit-test logic a test would catch a bug in, written while the code is
written and committed with it. Never mock the client's own code so that a test can exist: run the real client against a
local HTTP server the test starts or the client's own transport option, answering with the document's examples and
captured real responses. A package's logic is tested in that package, and a caller never tests it again.

## Code style

Each language has its own rules, which its linters and formatters enforce where they can:

| Language   | Rules                               |
| ---------- | ----------------------------------- |
| TypeScript | `.agents/rules/typescript-style.md` |
| Python     | `.agents/rules/python-style.md`     |
| Rust       | `.agents/rules/rust-style.md`       |
| Go         | `.agents/rules/go-style.md`         |

oxfmt formats Markdown, JSON, YAML and the TypeScript package at the root: tabs at width 4, 120 columns, prose wrapped.
typos checks spelling in American English. These rules apply in every package and no check catches them:

- An SDK reads like its language and agrees with the others on everything in `CONTRIBUTING.md`'s shared conventions. A
  change to shared behavior lands in every SDK, or is filed as a loose end for each one it does not reach yet
- Generated code is never edited by hand. Change the generator or the document, then regenerate
- The public surface is deliberate: every exported name is documented, and anything a developer should not reach stays
  private
- In an SDK, a live path never panics, throws an untyped error or exits. It returns or raises the SDK's own error types
- A doc comment wherever a function's name and signature do not already say what it does, and on every public item
- Comments for the reader, not the reviewer: no defense of a choice, no narration of visible code, and no plan, agent,
  plugin or skill names
- Items ordered top-down by call flow, entry point first, with no section-divider comments
- Types instead of doc comments that restate them, and an existing type reused before a new one is invented
- Focused, well-maintained dependencies over hand-rolled code for anything with a standard, and as few of them as a
  library can manage, since each one lands in every developer's lockfile
- Repo files say "the user" or "the owner", never a handle, and never a local path

## How tools run

| Work                                   | Run it with                                                      | Why                                                                  |
| -------------------------------------- | ---------------------------------------------------------------- | -------------------------------------------------------------------- |
| Root fixes and checks                  | `bun run <script>` at the root                                   | one entry point, the same scripts CI runs                            |
| Formatting Markdown, JSON, YAML and TS | `bun run format` or `bun run format:check`, never oxfmt directly | one config, one version                                              |
| A package's checks                     | its own toolchain from its directory, as the table above lists   | each package stands alone, as a developer who clones it would use it |
| Installing root packages               | `bun install`, `bun add -d <package>`                            | bun is the root package manager                                      |
| Refreshing the OpenAPI document        | `bun run openapi:refresh`, never an edit by hand                 | the script writes it in the one form a diff can be read in           |
| Editing agent rules and skills         | `.agents/`, then `bun run agents:sync`                           | `.claude/rules` and `.claude/skills` are generated copies            |
| Linting workflows                      | `bun run actionlint:check`, which needs Docker                   | actionlint runs from its pinned image                                |

## Agent files

`.agents/rules/` holds the rules above and `.agents/skills/` any shared skills. `.claude/rules/` and `.claude/skills/`
are generated copies for Claude Code: edit `.agents/`, then run `bun run agents:sync`, or `agents:check` fails in CI.

## Links in a report

Link a file as a markdown link to its absolute path in the worktree that changed it, with `:<line>` for a line. A bare
path is not clickable, and a relative target opens the main checkout's stale copy.

## Git and pull requests

- **Remotes.** `origin` is GitHub, `stats-cc/sdk`, and CI runs on GitHub Actions from `.github/workflows/`: `repo.yml`
  on every change, and each package's workflow when its files or the document change. Push any branch but `main` without
  asking. Pushing `main` needs the user's go-ahead
- **When to push.** Push when a task is finished and again when each follow-up on it is finished, before telling the
  user what changed, so the report matches the PR. CI runs on every push to a branch with an open PR, so the commits
  made along the way wait for that push
- **Pull requests.** Open a draft at the branch's first push:
  `gh pr create --draft --assignee @me --title "<commit-style title>" --body-file <file>`. Merging needs the user's
  go-ahead and every CI check passing. Landing it is `gh pr ready <number>`, `gh pr merge <number> --merge`, then
  `git pull --ff-only origin main` in the main checkout
- **Releases need the user's go-ahead.** None is set up yet, and nothing is published from this repo until one is
- **The go-ahead is the approval.** No settings rule prompts for a merge, a push to `main` or a release. Once the user
  says go ahead, run it yourself, without asking again or handing back the command. It covers what the user asked for,
  not the next one
- **Before handing back,** run `bun run fix` and `bun run check` at the root, then the check of each package that
  changed
- **Commit format:** `type(scope): description`, one line, no body, no co-authors, enforced by the `commit-msg` hook
  `bun install` sets up. `scope` is the package, `typescript`, `python`, `rust`, `cli` or `go`, or `repo` for the root.
  Types `feat fix refactor docs test chore perf style`
- **Commit as you go,** each time a piece of the work runs correctly. A commit is one working piece with the tests, docs
  and generated code that make it work, not one file or one kind of file

## stats.cc repos

The repos sit side by side in one directory, so each is at `../<repo>` from this repo's main checkout, the first entry
of `git worktree list`.

| Repo                | What it holds                                                              |
| ------------------- | -------------------------------------------------------------------------- |
| `stats-cc-backend`  | Rust APIs, pipelines and shared crates, the Siege API among them           |
| `stats-cc-frontend` | the site, desktop app and dashboards, as they move out of legacy           |
| `stats-cc-legacy`   | the current site (`frontend-nuxt`) and desktop app                         |
| `stats-cc-infra`    | Kubernetes manifests for Argo CD, sealed secrets, the Cloudflare Terraform |
| `sdk`               | this repo: the public SDKs and the `stats` CLI                             |

- **Tracking is Linear,** at `linear.app/statscc`, through the Linear MCP server. Create, plan and close issues there,
  not on GitHub. This repo's issues go in the `BE` team, alongside the API they wrap. A PR opens as a draft assigned to
  whoever opens it with `Fixes BE-<n>` in its body, which moves the issue as the PR opens and merges. Deferred work is
  an issue labeled `loose-end` in `BE`. Priority is Linear's field, Urgent for what blocks a release and High for what
  is next, and order between issues is a `blocked by` relation. Rough ideas land in the `INBOX` team's triage
