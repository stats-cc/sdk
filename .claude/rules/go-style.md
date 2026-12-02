---
paths:
    - "packages/go/**"
---

# Go style

The Go SDK follows the rules every package in this repo shares, in Go's idiom. Where a shared rule and standard Go
practice ([Effective Go](https://go.dev/doc/effective_go), the
[code review comments](https://go.dev/wiki/CodeReviewComments) and the [godoc conventions](https://go.dev/doc/comment))
pull apart, Go practice wins, and this file says so where it happens.

Rules marked **checked** fail CI, through `go vet`, `golangci-lint` with `packages/go/.golangci.yml` (its linters and
its gofumpt and goimports formatters), the blank-line check in `codegen/blanklines`, typos and the package's own tests.
The rest are held in code review. `bun moon run go:fix` repairs everything mechanical: formatting, imports and missing
blank lines.

## Formatting

- gofumpt and goimports (**checked**): gofmt plus a stricter layout, such as no blank line at the start or end of a
  function, no blank line between a call and the check of its error, standard imports grouped first, and adjacent
  parameters of one type grouped. Nothing is aligned by hand beyond what they do
- At most 120 columns, a tab counted as 4 (**checked** by `lll`). Break a long call at its arguments and a long
  condition into named values, as the rest of the package does
- No blank line at the start or end of any block (**checked** by `whitespace`)

### Blank lines

gofmt leaves blank lines to the author, so these rules group a function body into steps, the way paragraphs group prose
(**checked** by `go:blank-lines-check`):

- A statement of three or more lines is followed by a blank line when another statement follows it, such as an `if`,
  `switch` or `select`, a call or literal broken over lines, or a `go` or `defer` of a function literal. Single lines
  sit together, and a single line may lead straight into a multi-line statement, such as an `if` or a call with a struct
  literal
- A loop, `for` or `for range`, gets a blank line on both sides unless it opens or closes its block
- A comment belongs to the statement under it, so the blank line goes above the comment
- The one exception is Go's own: an `if` that checks what the statement above it just assigned, such as `if err != nil`
  under the call that returned `err`, sits right under that statement however many lines it spans

```go
// Good
reply, err := transport.Send(ctx, s.httpClient, req, s.timeout)
if err != nil {
	return failedAttempt(ctx, s, number, err)
}

meta := c.record(s, reply)

// Bad: no blank line after the if, and the loop is not set apart
reply, err := transport.Send(ctx, s.httpClient, req, s.timeout)
if err != nil {
	return failedAttempt(ctx, s, number, err)
}
meta := c.record(s, reply)
for _, value := range values {
	header.Add(name, value)
}
```

## Layout

- Everything a developer imports is the one package `statscc` at the module root, as in most Go API clients: one import,
  `statscc.NewClient`, `statscc.ErrNotFound`. A sub-package is added only where a developer would import it on its own,
  and none exists yet: webhook verification hangs off `client.Webhooks` and shares the package's errors and slug types,
  so it stays
- Mechanism a developer never calls lives under `internal/`, one package per concern, each tested on its own:
  `internal/retry` (when to retry and how long to wait), `internal/transport` (the URL, the header checks and one
  attempt over net/http) and `internal/signature` (the Standard Webhooks signature check). An internal package returns
  plain errors, and the root package turns them into its own error types
- A type the generator writes, and any method it adds to one, stays in the root package, because Go keeps a type's
  methods in its own package. The generator itself is its own module in `codegen/`
- `internal/examples/` holds programs the README quotes in full

## Files

- One concern per file, named for it. A resource is `<tag>.go`, after the OpenAPI tag it serves, such as `profiles.go`,
  and holds its service type, its methods and the pagination wiring they need. The mechanisms each have one file:
  `client.go`, `option.go`, `request.go`, `response.go`, `errors.go`, `validation.go`, `pagination.go` and `ptr.go`.
  Files of one feature share a prefix, so they sort together: `config.go` and `config_cache.go`, and `webhooks.go` (the
  service), `webhook.go` (the verifier), `webhook_events.go` and `webhook_handler.go`
- Generated files are `generated.go` (the types and each params struct's query encoding) and `generated_slugs.go` (the
  slug types and the config lookups)
- No `util.go`, `helpers.go` or `common.go` outside the tests. A function lives with the concern it serves, and one that
  serves none is a sign of a missing design
- A test file is named for what it tests, `<concern>_test.go`. Shared test scaffolding lives in `helpers_test.go`

## Item order

- Package clause, imports, constants, variables, types, then functions and methods (**checked** in part by `funcorder`,
  which keeps a constructor after its type and before its methods)
- A type's constructor and methods follow the type, and functions run top-down by call flow: the entry point first,
  helpers below in the order they are called
- No section-divider comments. The order is the structure

## Comments

Go practice wins on doc comments, which end in a period, unlike comments in the repo's Rust and TypeScript:

- Every exported identifier has a doc comment that starts with its name and is written in full sentences ending in a
  period (**checked** by `revive`'s `exported` rule and `godot`). It says what the identifier does for a caller, what a
  zero or nil value means, and which errors it returns. Link other identifiers as `[Name]` or `[*Name]`
- An unexported function gets a doc comment when its name and signature leave something unsaid: why it exists, an edge
  case, a unit, or what its error means. None for one whose name already says it
- A comment inside a function body says what the code cannot show, has no trailing period, and never narrates a branch
  the reader can already see
- Write for someone reading the code, not someone reviewing the change. A defense of a choice against the alternatives
  goes in the commit, unless the obvious alternative is itself the trap
- No em dashes, en dashes or semicolons in a comment. Start a new sentence instead
- Nothing refers to a plan or to the tooling the code was written with: no task id, no spec section, no agent, plugin or
  skill name. A reader a year from now has the code and nothing else
- Let types document values rather than a comment that restates them

```go
// Good: starts with its name, says what nil means, links the error type
// Get calls GET /v2/profiles/{profile_id}: the full profile. params may be nil.

// Bad: restates the signature, dash, no period
// Get - gets a profile by id
```

## API design

- One client, `*Client`, built by `NewClient(apiKey, opts...)`, with a service per OpenAPI tag as an exported field. A
  new setting is a functional `Option`, which works for the client and for a single call alike, never a new parameter or
  exported field
- Every method that sends a request takes a `context.Context` first (**checked** by `revive`'s `context-as-argument`),
  honors it while waiting between retries, and returns the context's own error when it ends
- Path parameters are positional, in path order. Query parameters are the generated `<Operation>Params` struct, passed
  by value when some are required and as a pointer, nil for none, when every one is optional. A body is the generated
  body type, by value
- A slug is the type of its config collection, from `openapi/slugs.json`, as `.agents/rules/sdk-config.md` sets out: a
  path parameter, a params field and a response field alike. An optional slug parameter is a plain value left out when
  empty rather than a pointer, so a caller writes `Playlist: "ranked"`. Nothing converts one kind of slug to another,
  and a lookup takes only its own kind
- A method returns a pointer to a struct and a slice by value. A list operation also has an `All` form returning
  `iter.Seq2[T, error]` and a `Pager` form, as `pagination.go` builds them
- The zero value or nil of every exported field, option and parameter is either useful or documented, as
  `WithTimeout(0)` sets no limit and a nil params pointer sends no query
- The exported surface is deliberate and small. Anything a developer should not reach stays unexported, and an export is
  added for a caller's need, not for a test's
- A type that is safe for concurrent use says so in its doc comment, and one that is not says that too, as `Pager` does

## Errors

- A failure is one of the package's error types, never an untyped `errors.New` from a live path: an `*APIError` for a
  response outside 2xx, `*ConnectionError`, `*TimeoutError`, `*DecodeError`, `*ConfigError` and
  `*WebhookVerificationError`. A class of error is a sentinel `ErrX` that `errors.Is` matches, and an error type is
  `XError`, which `errors.As` reaches
- An error string is lowercase, starts with `statscc: ` and ends without punctuation (**checked** by `revive`'s
  `error-strings`). Wrap with `%w`, and compare with `errors.Is` and `errors.As`, never `==` or a type assertion
  (**checked** by `errorlint`)
- Nothing on a live path panics. A library never prints or logs either: it returns the error and lets the caller decide
  (**checked** by `forbidigo`, which denies `fmt.Print*`, `print`, `println` and `log` outside tests, examples and the
  generator)
- No secret in an error message, a `String()` method or a panic: an API key, a webhook secret or a base URL's userinfo
  is never echoed back

## Types and naming

- Go initialisms: `ID`, `URL`, `HTTP`, and `IDs` for a list of ids (**checked** by `revive`'s `var-naming`), the same in
  the generator's configuration so generated and written code agree
- American English in identifiers, comments and messages (**checked** by `misspell` and typos)
- Reuse an existing type before inventing one: `time.Duration`, `time.Time`, `http.Header` and the generated types.
  Write a type by hand only for what the OpenAPI document cannot say, such as the webhook event bodies and a validation
  path segment that is a key or an index
- An id the API hands out is its own string type, such as `WebhookID`, so one kind of id cannot be passed for another.
  An enum is a string type with a constant per known value, and holds any value the API adds later
- Use `any`, never `interface{}` (**checked** by `revive`'s `use-any`), and the standard library's `slices`, `maps`,
  `cmp.Or` and `min`/`max` over hand-written loops and fallbacks (**checked** in part by `modernize` and `intrange`)

## Generated code

- `generated.go` and `generated_slugs.go` are written by `bun moon run go:generate` from `openapi/siege.json` and
  `openapi/slugs.json`, and never edited by hand. Change `codegen/`, then regenerate. CI fails when a committed file is
  stale (**checked** by `go:generate-check`)
- The generator edits oapi-codegen's output as Go syntax, never as text: the slug types, then the query methods. An
  entry of `openapi/slugs.json` that names a field or parameter the code lacks fails generation, so the two cannot drift
- `codegen/` is its own module, holding the generator and the blank-line check, so their dependencies never reach the
  SDK's `go.mod`
- Whatever the package needs per operation that the document describes, such as a params struct's query encoding, is
  generated too, rather than recovered at run time by reflection

## Dependencies

- The module depends on the standard library alone, so it adds nothing to a developer's `go.sum`. Anything with a
  standard is taken from the standard library before it is written by hand
- The module supports the oldest Go its CI tests, set by `go` in `go.mod`, and its code uses nothing newer (**checked**
  by the CI matrix). An API from a newer release, such as `testing.T.Context` or `testing/synctest`, waits until the
  oldest supported release has it. Here Go practice wins over the habit of reaching for the newest tool: an SDK is built
  by its users' toolchains, not ours

## Lints

- A `//nolint` names the linter and says why (**checked** by `nolintlint`)
- Beyond golangci-lint's standard set, `.golangci.yml` turns on linters for correctness (`bodyclose`, `errorlint`,
  `nilerr`, `noctx`, `contextcheck`, `containedctx`, `fatcontext`, `copyloopvar`, `recvcheck`), for the conventions
  above (`revive`, `godot`, `godoclint`, `misspell`, `forbidigo`, `funcorder`, `thelper`, `usetesting`) and for tidy
  code (`whitespace`, `dupword`, `embeddedstructfieldcheck`, `nestif`, `gocritic`, `perfsprint`, `unconvert`,
  `modernize`, `intrange`, `lll`). Its formatters are gofumpt and goimports
- `gosec` runs on everything but tests. Its weak-random warning is off package-wide, because retry jitter needs no
  cryptographic randomness
- Tests, examples and `internal/examples` may print, and examples may leave parameters unused, since they are read as
  documentation

## Tests

`.agents/rules/testing.md` holds the rules every package follows. In Go:

- A test is in the external `statscc_test` package and drives the client through its public surface against a
  `net/http/httptest` server. A calculation the public surface cannot pin exactly, such as the delay a jittered backoff
  picks, is pulled into an `internal/` package and tested there through that package's exported functions
- A response the test server sends comes from the OpenAPI document's examples first, built by `exampleResponse`, then
  from a response captured from the API under `testdata/responses/<case>.json`, loaded by `captured`. A body written in
  the test is kept for an answer the API cannot be made to give on demand, such as a 5xx or a conflict
- A webhook test verifies a real delivery from stats.cc under `testdata/webhooks/delivery-<event>.json`, loaded by
  `delivery`, and signs sample bodies written to each event's documented shape, loaded by `webhookBody`, with a test
  secret
- Table-driven where several cases share one shape, with the case named in the failure message
- Every README snippet is the body of an `Example` function or part of a program under `internal/examples/`, which
  `readme_test.go` checks, and every snippet of the developer site's docs is a function in `docs_test.go`, run against a
  stand-in API answering with the document's examples. An example with an `// Output:` comment runs, so it prints what
  it says (**checked** by `go test`)
- A test waits on a goroutine or a timer with a bounded wait, never a bare sleep, and a test of background work proves
  that no goroutine of the package outlives it, as `waitForNoPackageGoroutines` does
- `go:test-race` passes (**checked** on the latest Go), and `go:test` on every Go release CI tests

## Commands

Each CI job runs a moon task, which `bun moon run go:<task>` runs locally from the repo root:

| Task                       | What it runs                                                      |
| -------------------------- | ----------------------------------------------------------------- |
| `go:generate`              | the generator, writing both generated files                       |
| `go:fix`                   | gofumpt and goimports, then the blank-line fixer                  |
| `go:check`                 | every check below, as CI's `check` job runs them on the newest Go |
| `go:generate-check`        | fails when a generated file is stale                              |
| `go:fmt-check`             | fails when gofumpt or goimports would change a file               |
| `go:blank-lines-check`     | fails where a blank line the rule asks for is missing             |
| `go:vet`, `go:vet-codegen` | `go vet` over the SDK and over `codegen/`                         |
| `go:lint`                  | golangci-lint over the SDK and over `codegen/`                    |
| `go:test`, `go:test-race`  | the SDK's tests, the second under the race detector               |
| `go:test-codegen`          | the generator's and the blank-line check's own tests              |

CI's `test` job runs `go:vet` and `go:test` on every supported Go. `-race` needs cgo and a C compiler, so on Windows run
it in a container from the repo root:
`docker run --rm -v "$PWD:/src" -w /src/packages/go golang:1.27 go test -race ./...`
