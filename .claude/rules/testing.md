# Testing

## What gets a unit test

Logic a test would catch a bug in: request building, query and path encoding, response decoding, error mapping, retry
and backoff decisions, pagination, webhook signature checks, and any chain of functions built as part of a larger task.
Write it while the code is written, by TDD or straight after each piece works, and commit it with the code. Generated
types and wiring that hold no logic of their own need none, since the generator's `--check` already proves they match
the document.

A test checks behavior a developer can see through the public surface: what the client sends, what a call returns or
raises, what an iterator yields. Reach into a private function only for a calculation the public surface cannot pin
exactly, such as the delay a jittered backoff picks.

## Test a package's logic in that package

Each package tests its own behavior once. The CLI does not test again what the Rust SDK under it already tests: a CLI
test covers the CLI's own logic, such as argument parsing, output and exit codes, and may run through the SDK to get
there. No package tests another language's package, and the shared conventions in `CONTRIBUTING.md` are checked in each
package against that package.

## Never mock to make something testable

Do not mock the client's own code, such as a stub request function, a patched retry loop or a fake response type, so
that a test can exist. A mock that restates what the implementation does tests the mock, and it passes for as long as
both are wrong together.

The network is the one thing a test stands in for, and it does so below the client, so every byte the client sends and
decodes goes through the code a developer runs:

- **A real local HTTP server** the test starts on a free port, which answers in the API's shape and records what it
  received, such as `wiremock` in Rust and `net/http/httptest` in Go
- **The client's own transport option**, where the language's HTTP stack has a documented in-process transport, such as
  the `fetch` option in TypeScript and an `httpx.MockTransport` passed as `http_client` in Python. It is a public option
  a developer can use too, so a test through it exercises the same request and response handling

Time follows the same rule. A wait or a timestamp check takes `now` or the delay as a plain input, so a test passes a
fixed value, as webhook verification takes `now` in every SDK. Where a real wait sits in the way, the test skips it the
way the language does, such as fake timers in Vitest, rather than sleeping.

When the only way to reach some logic is to mock everything around it, the design is the problem: pull the computation
out of the I/O so it takes plain data and returns plain data, then test that directly. A call against the live API is
checked by hand, or by a temporary run kept out of the commit, never by a committed test that needs a key or the
network.

## Fixtures of real API responses

A response a test serves is the API's own, never one written to fit the code:

- **The document's examples first.** `openapi/siege.json` carries an example for each operation, and every SDK already
  builds its stand-in responses from it, so a test follows the document when it is refreshed. Read the pinned document
  at `../../openapi/siege.json` relative to the package, never a copy
- **Captured responses for what the examples miss**, such as an error body, a response with rate-limit headers, a page
  in the middle of a walk or an enum value the SDK does not know yet. Capture the real response, keep it to the smallest
  payload that still covers the case, strip keys, emails and any other personal data, and commit it as JSON in the
  package's test data directory, named for the case it covers
- **Webhook requests** are deliveries captured from the stats.cc webhooks service: the headers, the raw body as a string
  and the signing secret of the throwaway local endpoint it went to, so a test verifies the very signature the service
  sent. A field the local data cannot produce, such as a ranked `rank_points_change` or a profile's `ranks`, comes from
  the sample bodies the webhooks service's own tests pin, signed in the test with a test secret

Each package keeps its fixtures where its language expects them, next to the helper that serves the document's examples
and the tests that run its README samples:

| Package    | Fixtures                                  | Document examples                      | README samples                                                        |
| ---------- | ----------------------------------------- | -------------------------------------- | --------------------------------------------------------------------- |
| TypeScript | `packages/typescript/test/fixtures/`      | `test/document.ts`                     | `test/readme/`, one module per sample, `readme.test.ts`               |
| Python     | `packages/python/tests/fixtures/`         | `tests/document.py`                    | `tests/test_readme.py`, a local server answering as the document does |
| Rust       | `packages/rust/tests/fixtures/`           | `tests/common/mod.rs`                  | the README, compiled as doc tests by `src/lib.rs`                     |
| CLI        | `cli/tests/fixtures/`                     | `tests/common/mod.rs`                  | none yet                                                              |
| Go         | `packages/go/testdata/`, which `go` skips | `exampleResponse` in `helpers_test.go` | `Example` functions, which `readme_test.go` checks                    |

A fixture is decoded into the very types the SDK returns, so a test that loads one proves the types decode real data.
Add a fixture per behavior worth pinning, rather than growing one file.

## Snapshots are a contract

Where an output is large and exact, such as the CLI's printed tables and JSON or a generated request, a snapshot may pin
it: `insta` in Rust, `toMatchSnapshot` or `toMatchFileSnapshot` in Vitest, golden files under `testdata/` in Go and a
committed expected file in Python. Make the output deterministic first: a fixed id and time in place of a generated one,
and an explicit sort.

A snapshot that changes is a behavior change until proven otherwise. Updating one, by `cargo insta accept`, `vitest -u`,
a `-update` flag or rewriting the file, is for a change that was intended and reviewed, never for turning a red test
green. A rejected snapshot, such as Rust's `*.snap.new`, is deleted, not committed.

## Docs are tested

Every code sample in a README runs, or compiles where running needs the network, in that package's test suite, so a
renamed method cannot leave a stale example behind. A doc test runs against the same local server or transport as any
other test.
