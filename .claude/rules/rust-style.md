---
paths:
    - "packages/rust/**"
    - "cli/**"
---

# Rust style

The Rust in this repo is the `statscc` crate in `packages/rust`, its generator in `packages/rust/codegen`, and the
`stats` command line in `cli`. This file is how they are written, and what a published library owes the people who
depend on it.

Rules marked **checked** fail CI through rustfmt, clippy, rustdoc, the compiler or the blank-line check in
`packages/rust/codegen/src/bin/blank-lines.rs`. The rest, the comment punctuation among them, are held in code review.
`bun moon run rust:fix cli:fix` formats, then adds the missing blank lines.

## Commands

Run from the repo root. CI runs the same tasks.

| Job                                         | Command                                               |
| ------------------------------------------- | ----------------------------------------------------- |
| Regenerate the SDK's types and lookups      | `bun moon run rust:generate`                          |
| Format                                      | `bun moon run rust:fix cli:fix`                       |
| Every check CI runs                         | `bun moon run rust:check cli:check`                   |
| The SDK on its minimum supported Rust, 1.88 | `bun moon run rust:msrv`                              |
| One test, while iterating                   | `cargo test --package statscc --test config <filter>` |
| A release build of `stats`                  | `bun moon run cli:release-build`                      |

## Formatting

- rustfmt with the root `rustfmt.toml`, at its default indentation and width (**checked**)

### Blank lines

rustfmt leaves blank lines to the author, so these rules group a function body into steps, the way paragraphs group
prose (**checked** by `rust:blank-lines-check` and `cli:blank-lines-check`):

- A statement of three or more lines is followed by a blank line when another statement follows it. Single lines sit
  together, and a single line may lead straight into a multi-line statement, such as a builder, an `if` or a `match`
- A loop, `for`, `while` or `loop`, gets a blank line on both sides unless it opens or closes its block
- A comment belongs to the statement under it, so the blank line goes above the comment
- The rules hold inside every block, a closure's included. `use` lines inside a block are exempt, and a macro's body,
  such as `json!` or `tokio::select!`, is left to the author

```rust
// Good
let api_key = match self.api_key {
    ApiKey::FromEnv => read_env("STATSCC_API_KEY"),
    ApiKey::None => None,
    ApiKey::Key(key) => Some(key),
};

let base_url = parse_base_url(self.base_url)?;

// Bad: no blank line after the multi-line block
let api_key = match self.api_key {
    ApiKey::FromEnv => read_env("STATSCC_API_KEY"),
    ApiKey::None => None,
    ApiKey::Key(key) => Some(key),
};
let base_url = parse_base_url(self.base_url)?;

// Good: the loop stands apart from the statements around it
let mut headers = HeaderMap::new();

for (name, value) in &self.headers {
    headers.insert(name.clone(), value.clone());
}
```

## Item order

- `use` declarations, then `mod` declarations, then constants and statics, then types, then impls and functions
- Functions run top-down by call flow: the entry point first, helpers below in the order they are called. A type's
  public methods come before the private helpers they call
- A trait impl lists its items in the trait's own order, so the two read side by side
- No section-divider comments. The order is the structure

## Modules

- One job per module, named for it: `retry` decides whether and how long to wait, `request` sends, `pagination` walks
  pages, `error` maps a failed response to a variant. A reader learns one piece without reading the others
- Keep everything private that a caller does not need. `pub(crate)` for what the crate's other modules share, and a
  sealed trait for an extension point the crate wants to own, such as `Params` and `Paginated`
- No dead code, commented-out code or leftover scaffolding

## Manifests

- One Cargo workspace holds the three crates: `statscc` in `packages/rust`, its generator in `packages/rust/codegen` and
  `statscc-cli` in `cli`. The root `Cargo.toml` is the workspace manifest and nothing else, and the crates share its
  lockfile, its `target` directory, and the root `clippy.toml` and `rustfmt.toml`. `statscc` and `statscc-cli` are still
  published on their own
- A crate's `Cargo.toml` orders its tables `package`, `lib` or `bin`, `lints`, `features`, `dependencies`,
  `dev-dependencies`
- Every external crate of the workspace is declared once in its `[workspace.dependencies]` with its version and the
  features every member needs, and each member takes it as `{ workspace = true }`, adding only its own features

## Comments

- Concise and as needed. Never restate the code
- Write for someone reading the code, not someone reviewing the change. A comment says what the code cannot show: why it
  exists, an edge case, a unit, a trap. A defense of a choice against the alternatives goes in the commit, unless the
  obvious alternative is itself the trap
- Never narrate a guard or branch the reader can already see
- A private function gets a `///` doc comment when its name and body leave something unsaid. None is needed for a trait
  impl method, a function whose name already says what it does, or a simple one-line function
- No `//!` banners that only narrate
- No em dashes, en dashes or semicolons. Start a new sentence instead
- No period at the end of a comment, doc comments included. A period only separates sentences on one line, and the last
  sentence still has none
- A longer explanation of non-obvious logic may run several paragraphs, separated by a blank comment line
- Never narrate code that was replaced
- **Nothing in the code refers to a plan or to the tooling it was written with.** No task or decision id, no planning
  document, no agent, plugin or skill name. Write the reason itself. The same holds for a commit message and a README

```rust
// Good: doc comment, two sentences on one line, no trailing period
/// The wait before retry number `attempt`, counted from 1. Doubles from 0.5 s up to 8 s

// Bad: dash, semicolon, trailing period
/// The wait before a retry — doubles each time; capped at 8 s.
```

## Public API documentation

The crate's rustdoc is its reference. docs.rs renders it, and a developer reads it in their editor, so the rule above on
doc comments reverses for everything public:

- Every public item has a `///` saying what it is and, where the name and type leave it unsaid, its unit, range, what
  `None` means, and which config map a slug resolves against (**checked** by `missing_docs`)
- Every public method that calls the API names its route, as in `` `GET /v2/profiles/{profile_id}`: the full profile ``,
  and the scope the route needs where it differs from its resource's
- A function that returns `Result` has an `# Errors` section naming the variants it returns and when
- Every resource method and every type a caller builds has an example. Examples are doc tests that compile: `no_run` for
  anything that would call the API, and a plain doc test that runs where the example needs no network, as webhook
  verification does (**checked** by `cargo test --doc`)
- An example uses `?` inside a hidden `async fn run(statscc: statscc::StatsCC) -> statscc::Result<()>`, never `unwrap`,
  so it reads like code a caller would write
- An intra-doc link resolves (**checked** by `cargo doc` with `-D warnings`)
- The comment rules still apply, so no trailing period, dash or semicolon

````rust
/// `GET /v2/matches/{match_id}`: one match with its rounds and every participating profile
///
/// ```no_run
/// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
/// let found = statscc.matches().get("7d1faf77-1b21-4ad3-b6df-3368e087a9f4").await?;
/// # Ok(())
/// # }
/// ```
pub fn get(&self, match_id: &str) -> Request<MatchDetailsEntity> {
````

## Semver and the public surface

The crate's public surface is what the docs site and every package README document, and each change to it is a semver
decision:

- A public struct a caller reads but never builds, and a public error enum, is `#[non_exhaustive]`, so a field or
  variant can be added in a minor release. `ApiError`, `ResponseMeta` and `Error` are
- The generated string enums and tagged unions are not `#[non_exhaustive]`. Each has an `Unknown` variant instead, so a
  value the API adds still decodes and a `match` on the known ones stays exhaustive
- A builder or options type takes each option through a method and builds with `build`, so an option can be added
  without breaking a caller
- Renaming or removing a public item, a public field, a variant, or changing a signature is a breaking change. Make it
  only for a real defect, and record it in the pull request with the docs lines it affects
- A public method that returns a value and has no side effect is `#[must_use]`, and so is a type that does nothing until
  it is awaited or built, such as `Request` and `ClientBuilder`
- A type a caller shares across tasks is `Send + Sync`, and a test asserts it, so a change that loses it fails CI
- Never re-export a dependency. The public API names `http::HeaderMap` and `reqwest::Client` where a caller passes one
  in, and a caller depends on those crates itself. A crate's error is boxed rather than exposed, as `Error::Connection`
  boxes reqwest's, so a major release of a dependency is not one of the SDK
- Generated code is never edited by hand. Change `packages/rust/codegen` and run `bun moon run rust:generate`

## Errors and panics

- Library code never panics on a live path. No `unwrap`, `expect`, `panic!`, `unreachable!`, indexing that can go out of
  bounds, or arithmetic that can overflow on input from a caller or the API (**checked** for `unwrap`, `expect` and
  `panic`). Return an `Error`, or fall back with `unwrap_or`, `unwrap_or_else` or `unwrap_or_default`
- A failure a caller can act on gets its own variant of `statscc::Error`. A failure only a person fixes, such as an
  invalid base URL, is `Error::Config` with a message that names what is wrong
- An error message is lowercase, has no trailing period, and never holds a secret
- The command line uses `anyhow` and adds context with `.context`, saying what it was doing in words a user knows. Its
  `main` prints the error chain and a hint where there is one, and exits 1. Usage errors exit 2, as clap does
- Tests may unwrap. Each test file allows `clippy::unwrap_used`, `clippy::expect_used` and `clippy::panic` at its root

## Secrets

- An API key or webhook secret never reaches a log line, a `Debug` output, an error message or a panic. A type that
  holds one writes its own `Debug` that prints `<redacted>` or a count, and a test asserts it
- The API key is a sensitive `HeaderValue`, so the HTTP stack leaves it out of its own logs too
- Webhook signatures are compared in constant time, through `hmac`'s `verify_slice`, never with `==`

## Types and naming

- Reuse an existing type before inventing one: a generated type, an `http` type, a `std` type
- Use an enum instead of `Option` when `None` stands for a specific state, and never nest `Option`s

```rust
// Unclear: does None mean read the environment or send no key?
api_key: Option<Option<String>>,

// Clear: every state is named
enum ApiKey {
    FromEnv,
    None,
    Key(String),
}
```

- Names follow the API's own: a resource is the document's tag, a method is the operation, a parameter keeps the API's
  `snake_case` field name. The cross-SDK names in `docs/conventions.md` win over a name that reads better in Rust
- American English in identifiers, comments and messages

## Features and MSRV

- Every feature is additive, documented in the crate README and the crate root's docs, and builds on its own. The TLS
  backend is the crate's only choice today: `rustls-tls` by default, `native-tls` instead
- The minimum supported Rust version is `rust-version` in the workspace manifest. CI checks the crate on exactly that
  version, so raising it is a deliberate change made in the manifest, the README and the workflow together
- A new dependency must build on the MSRV with `--locked`

## Dependencies

- Prefer popular, well-maintained crates over hand-rolled code for anything with a standard: `hmac` and `sha2` for
  signatures, `httpdate` for HTTP dates, `url` for URLs
- The library keeps its dependency tree small, because every dependency is compiled by everyone who depends on it. A
  helper crate such as `itertools` is not worth adding to the library for a shorter chain
- In the command line and the generator, reach for `itertools` wherever it makes an iterator chain shorter or clearer:
  `join` over collecting strings to join them, `sorted_by` over a temporary `Vec` sorted in place, and the like
- Avoid grab-bag utility crates. Import focused, single-purpose ones

## Lints

- `unsafe_code` is forbidden, and `dbg!`, `todo!`, `unimplemented!`, `println!` and `eprintln!` are denied
  (**checked**). The command line and the generator allow printing at their crate root with a `reason`
- `.unwrap()`, `.expect()` and `panic!` are denied outside tests (**checked**). In the command line, `.expect` belongs
  only where a panic is the right answer, and its message states the invariant
- `missing_docs` and `missing_debug_implementations` are denied in the library (**checked**)
- `clippy.toml` disallows `map_or` and `map_or_else` (use `map(..).unwrap_or(..)`) and raw `std::env::var`
  (**checked**). The SDK reads `STATSCC_API_KEY` and `STATSCC_BASE_URL` in one function that allows it with a `reason`.
  The command line takes its environment through clap, apart from the API key, which it resolves in one place
- A lint is silenced with `#[expect(.., reason = "..")]` on the smallest item that needs it, never `#[allow]`, so an
  exception that is no longer needed fails the build. Generated code is the one `#[allow]`
- CI builds with `RUSTFLAGS=-D warnings` and `RUSTDOCFLAGS=-D warnings`
