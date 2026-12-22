---
paths:
    - "packages/typescript/**/*.ts"
    - "packages/typescript/**/*.cts"
    - "packages/typescript/**/*.mjs"
    - "packages/typescript/**/*.cjs"
    - "scripts/**/*.mjs"
---

# TypeScript style

Rules marked **checked** fail CI. `bun moon run typescript:lint` runs oxlint with the package's `.oxlintrc.json`, `tsc`
under the strict settings in its `tsconfig.json`, and `scripts/style-check.mjs` for the comment and blank line rules no
linter covers. `bun moon run typescript:fix` repairs trailing periods and blank lines. The rest are held in code review.

## Formatting

- oxfmt with the root `.oxfmtrc.json`: tabs at width 4, 120 columns, double quotes, trailing commas (**checked** by
  `bun moon run repo:format-check`)

### Blank lines

oxfmt leaves blank lines to the author, so these rules group a function body into steps, the way paragraphs group prose
(**checked** by `scripts/style-check.mjs` in `typescript:lint`):

- A statement of three or more lines is followed by a blank line when another statement follows it, and so is a class
  member. Single lines sit together, and a single line may lead straight into a multi-line statement, such as an `if` or
  a call with an object argument
- A loop, `for` or `while`, gets a blank line on both sides unless it opens or closes its block
- A comment belongs to the statement under it, so the blank line goes above the comment
- Imports and re-exports are exempt

```ts
// Good
const response = await transport.fetch(url, {
	method: spec.method,
	signal: scope.signal,
});

const meta = readResponseMeta(response);

// Bad: no blank line after the multi-line statement
const response = await transport.fetch(url, {
	method: spec.method,
	signal: scope.signal,
});
const meta = readResponseMeta(response);

// Good: the loop stands apart from the statements around it
const items: TItem[] = [];

for await (const item of this) {
	items.push(item);
}

return items;
```

## Item order

- Imports, then constants, then types, then classes and functions
- Functions run top-down by call flow: the exported entry point first, helpers below in the order they are called
- A class lists its fields, then its constructor, then its public members, then its `#private` ones in the order the
  public ones call them
- No section-divider comments. The order is the structure

## Modules and exports

- One job per file. `src/core/` holds the transport: the request loop, retries, response headers, errors, pagination and
  the promise every method returns. `src/resources/` holds one class per OpenAPI tag, `src/config/` the config cache,
  `src/webhooks/` signature verification and the event types, and `src/generated/` what `scripts/generate.mjs` writes:
  the document's types, the slug types and the `SiegeConfig` lookups
- `src/index.ts` is the public surface. Everything a consumer may import is re-exported there by name, and anything it
  leaves out is internal even when its own module exports it. A change to it is a change to the public API. The
  generated document types and slug types are re-exported whole, since every name in them is public
- Named exports only (**checked**). A config file a tool loads by its default export, and the README's Workers sample,
  are the exceptions
- `import type` for an import used only as a type (**checked**), and no import cycle (**checked**)
- Relative imports name the `.js` file they compile to (**checked** by `tsc` under `NodeNext`)
- Private state is a `#private` field, never the `private` keyword, so it stays private at runtime too. A constructor
  kept for a static factory, such as `SiegeConfig.from`, is the one `private`, since a constructor has no `#` form

## Comments

- Concise and as needed. Never restate the code
- Write for someone reading the code, not someone reviewing the change. A comment says what the code cannot show: why it
  exists, an edge case, a unit, a trap. A defense of a choice against the alternatives goes in the commit, unless the
  obvious alternative is itself the trap
- Never narrate a guard or branch the reader can already see
- `/** */` for a doc comment on a declaration, `//` for anything else
- No em dashes, en dashes or semicolons (**checked**). Start a new sentence instead. Code spans and fenced code are
  exempt
- No period at the end of a comment (**checked**). A period only separates sentences, and the last sentence of each
  paragraph has none. An ellipsis is allowed
- A longer explanation of non-obvious logic may run several paragraphs, separated by a blank comment line
- Never narrate code that was replaced
- **Nothing in the code refers to a plan or to the tooling it was written with** (**checked** for plan files and
  decision ids). No task or decision id, no `SPEC.md` or `PLAN.md`, no agent, plugin or skill name. Write the reason
  itself rather than a pointer to where it was decided. The same holds for a commit message and the README

```ts
// Good: doc comment, two sentences on one line, no trailing period
/** Retries a 429 other than `quota_exceeded`. A quota lasts until its window resets, so retrying cannot help */

// Bad: dash, semicolon, trailing period
/** Retries a 429 — except quota_exceeded; that lasts until the window resets. */
```

## Public API docs

A developer reads the SDK's doc comments in their editor, so on the public surface the rule against restating types
reverses:

- Every declaration exported from a module in `src` gets a `/** */` doc comment (**checked**). On anything
  `src/index.ts` re-exports it is the reference a developer reads
- A resource method's doc comment opens with its route in a code span, such as `` `GET /v2/profiles/{profile_id}` ``,
  then says what it returns, any scope beyond the resource's own, and which error a caller should expect
- An option, a response field and an error property say their unit, their default, and what `null` or absence means,
  wherever the name and type leave it unsaid
- `{@link Name}` for a reference to another exported declaration, and an example in a fenced `ts` block where usage is
  not obvious from the signature

## Types

- No `any` (**checked**). `unknown` only where data enters untyped, such as a header, a parsed body or a value a
  JavaScript caller passes, narrowed by a type guard on the spot
- A body the API or a webhook sends is cast to its generated type where it is decoded, and never validated: in
  `src/core/request.ts`, in `ValidationError`'s `issues` and in `verifyWebhook`. The OpenAPI document is the contract,
  and a field the API adds later passes through
- A type error is fixed in the types, never silenced. No non-null `!` (**checked**), no `@ts-ignore` or `@ts-nocheck`
  (**checked**), and no `as` that hides a mismatch, such as `as unknown as`. `@ts-expect-error` appears only in
  `test-d/`, where the expected error is the assertion (**checked**)
- `===` and `!==`, never `==` (**checked**)
- `src/generated/` is never edited by hand. Change `openapi/siege.json` through its refresh script, or
  `scripts/generate.mjs`, and regenerate (**checked** by `bun moon run typescript:generate-check`)
- Reuse a generated type before writing one. Parameters are `QueryOf<"operation_id">`, bodies `BodyOf` and responses
  `ResponseOf`. Hand-written types cover only what the document does not describe: the webhook events, the client's
  options and the response state
- A slug is the branded type `openapi/slugs.json` generates for its collection, such as `RankSlug`, so one kind is never
  passed where another is expected. A request parameter takes `SlugParam<RankSlug>`, which also takes a plain string, a
  response field carries the slug type, and a `SiegeConfig` lookup takes only the slug type.
  `.agents/rules/sdk-config.md` holds the names every SDK shares
- `interface` for an object shape, `type` for a union, an alias or a mapped type (**checked**)
- An optional property is typed `?: T | undefined`, so a caller compiling under `exactOptionalPropertyTypes` can pass a
  value that may be undefined
- A string set the API may grow, such as `ErrorKind`, is the known values plus `(string & {})`, so editors complete the
  known ones and a new one still type-checks
- `tsconfig.json` turns on `strict`, `exactOptionalPropertyTypes`, `noUncheckedIndexedAccess` and the other strict flags
  (**checked**), and `test-d/` compiles the public surface against the built package under the same settings with
  `skipLibCheck` off

## Errors

- Everything the SDK throws because of a response, the network or a webhook request is a `StatsCCError` subclass, with
  `cause` set to the error underneath when there is one
- A caller's misuse that no retry could fix, such as a missing `fetch` or a webhook secret that is not base64, is a
  `TypeError`
- No API key, webhook secret or signature in an error message or a thrown value

## Runtime

- `src` runs on Node 20 and later, browsers, Cloudflare Workers, Deno and Bun, so it uses web platform APIs only:
  `fetch`, `URL`, `Headers`, `AbortController`, `TextEncoder`, `crypto.subtle`. No `node:` module (**checked** by
  `no-restricted-imports`) and no Node global (**checked** by `types: []` in `tsconfig.json`, which leaves `process` and
  `Buffer` undeclared)
- No `console` in `src` (**checked**). The SDK reports through what it returns and throws
- No module-level mutable state. The client resolves its options once and hands each resource the result

## Dependencies

- No runtime dependency, so the package installs nothing else and runs everywhere `fetch` does. Where a standard has a
  reference implementation, such as Standard Webhooks, the tests check the SDK against its published test vectors
- Dev dependencies are focused, well-maintained packages over hand-rolled code for anything with a standard:
  `openapi-typescript` for the types, `vitest` for tests, `publint` and `@arethetypeswrong/cli` for the package shape,
  and `express` to serve the README's Express sample. Each is pinned to an exact version
- A script in `scripts/` is plain `.mjs` that Node runs directly, so a cold clone needs only `bun install`

## Tests

The shared rules are in `.agents/rules/testing.md`. In this package:

- `vitest`, with a file per concern under `test/`. `test-d/` holds compile-only checks of the public types, built
  against `dist/` by `bun moon run typescript:test-types`
- A test drives the SDK through its public API. The `fetch` option is the documented seam between the SDK and the
  network, so a test passes a `fetch` from `test/helpers.ts` that answers with real `Response` objects, as the API
  would, and asserts on the requests it received. No `vi.mock` or `vi.doMock` of a module and no `vi.spyOn`
  (**checked**)
- A response comes from the document first: `test/document.ts` builds an operation's body from
  `../../openapi/siege.json`, its example where it has one and its schema otherwise. What the document leaves out, such
  as a request id, rate-limit headers or a page of a real walk, is a capture in `test/fixtures/responses/`, stripped of
  keys and personal data. Webhook bodies in `test/fixtures/webhooks/` are real deliveries and sample bodies written to
  each event's documented shape, as [testing.md](testing.md) says
- Timing logic is a pure function, such as `retryDelayMs`, tested with its inputs, jitter included. The request loop
  around it skips its waits with Vitest's fake timers, never a real sleep or a stubbed `Math.random`
- Webhook tests sign with `node:crypto`, an implementation independent of the SDK's, and pass the Standard Webhooks
  reference vector
- Every `ts` sample in the README is held verbatim by a module in `test/readme/`, which `test/readme.test.ts` checks and
  runs against the documented responses, so a sample that stops compiling or running fails the build (**checked**). The
  samples follow these rules too, since the style check reads those modules
- A test may import `node:` modules and use `console`. `src` may not

## Packaging

- `package.json` ships ESM and CommonJS builds, each with its own declarations under its `exports` condition,
  `sideEffects: false`, and `files` limited to `dist`, `README.md` and `LICENSE` (**checked** by `publint --strict` and
  `attw` in `typescript:test-package`, and by `typescript:test-smoke` on every supported Node)
- `VERSION` in `src/version.ts` equals the `version` in `package.json` (**checked** by a test)
- Every task in `moon.yml` works from a cold clone, and `bun moon run typescript:check` runs everything CI runs. A new
  step is a new task there, never a `package.json` script
