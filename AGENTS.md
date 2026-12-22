# AGENTS.md

Guidance for coding agents in the stats.cc SDK repo. Read [CONTRIBUTING.md](CONTRIBUTING.md) first: it holds the setup,
every command, the OpenAPI workflow and the commit format, and this file adds only what an agent needs on top.

## Project

The official SDKs and CLI for the stats.cc Rainbow Six Siege API. Each SDK is a hand-written client over types generated
from `openapi/siege.json`, so every SDK has the same operations, names, errors, retries, pagination and webhook
verification, as [docs/conventions.md](docs/conventions.md) lists. Everything in this repo is tracked through its own
GitHub issues and pull requests.

## Commands

Every command is a moon task, `bun moon run <project>:<task>`, and CI runs the same tasks. CONTRIBUTING.md lists them.
Before handing back, run:

```sh
bun moon run repo:fix <package>:fix         # for each package that changed
bun moon run repo:check <package>:check
```

Never run a tool directly when a task exists for it, and never edit `openapi/siege.json` by hand: refresh it with
`repo:openapi-refresh` or `repo:openapi-update`.

## Rules

| Rule                                                     | Covers                                                                |
| -------------------------------------------------------- | --------------------------------------------------------------------- |
| [testing.md](.agents/rules/testing.md)                   | what gets a test, real local servers instead of mocks, fixtures, docs |
| [sdk-config.md](.agents/rules/sdk-config.md)             | the config cache and typed slugs every SDK implements the same way    |
| [typescript-style.md](.agents/rules/typescript-style.md) | TypeScript, and the JavaScript in `scripts/`                          |
| [python-style.md](.agents/rules/python-style.md)         | Python                                                                |
| [rust-style.md](.agents/rules/rust-style.md)             | Rust, the SDK and the CLI                                             |
| [go-style.md](.agents/rules/go-style.md)                 | Go                                                                    |

These hold in every package, and no check fully catches them:

- An SDK reads like its language and agrees with the others on everything in docs/conventions.md. A change to shared
  behavior lands in every SDK, or is filed as an issue for each one it does not reach yet
- Generated code is never edited by hand. Change the generator or the document, then regenerate
- The public surface is deliberate: every exported name is documented, and anything a developer should not reach stays
  private
- In an SDK, a live path never panics, throws an untyped error or exits. It returns or raises the SDK's own error types
- Comments are for the reader, not the reviewer: no defense of a choice, no narration of visible code, and no plan,
  issue, agent, plugin or skill names
- Items run top-down by call flow, entry point first, with no section-divider comments
- A focused, well-maintained dependency beats hand-rolled code for anything with a standard, but each one lands in every
  developer's lockfile, so a library takes as few as it can
- Repo files never name a person or a local path

## Agent files

`.agents/rules/` and `.agents/skills/` are the source. `.claude/rules/` and `.claude/skills/` are copies for Claude
Code: edit `.agents/`, then run `bun moon run repo:agents-sync`, or `repo:check` fails.

## Git and pull requests

- Commit as you go, each time a piece works: one working piece with its tests, docs and generated code
- Commits follow the format in CONTRIBUTING.md, which the commit-msg hook enforces. Never skip the hook
- Push any branch but `main`. Pushing `main`, merging and releasing need the owner's go-ahead
- Open a pull request as a draft: `gh pr create --draft --title "<commit-style title>" --body-file <file>`, with
  `Fixes #<issue>` in the body when it closes one
- Work left for later is a GitHub issue labeled `loose-end`, never only a line in a pull request
