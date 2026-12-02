---
paths:
    - "packages/python/**"
---

# Python style

Rules marked **checked** fail CI, through the `[tool.ruff]`, `[tool.mypy]` and `[tool.pyright]` tables in
`packages/python/pyproject.toml` and `scripts/style_check.py` for the blank-line rules ruff does not cover.
`bun moon run python:fix` adds a missing blank line. The rest are held in code review.

## Formatting

- `ruff format` at a 120-column line, four spaces, double quotes (**checked**)

### Blank lines

ruff leaves blank lines inside a function to the author, so these rules group a function body into steps, the way
paragraphs group prose (**checked** by `scripts/style_check.py` in `python:lint`):

- A statement of three or more lines is followed by a blank line when another statement follows it. Single lines sit
  together, and a single line may lead straight into a multi-line statement, such as an `if`, a `with` or a call with
  its arguments on their own lines
- A loop, `for` or `while`, gets a blank line on both sides unless it opens or closes its block
- A comment belongs to the statement under it, so the blank line goes above the comment
- Imports and docstrings are exempt, and an attribute docstring belongs to the statement above it

```python
# Good
response = self._http.request(
    prepared.method,
    prepared.url,
)

meta = ResponseMeta.from_response(response)

# Bad: no blank line after the multi-line statement
response = self._http.request(
    prepared.method,
    prepared.url,
)
meta = ResponseMeta.from_response(response)

# Good: the loop stands apart from the statements around it
pairs: list[tuple[str, str]] = []

for key, value in query.items():
    pairs.append((key, str(value)))

return pairs
```

- Imports sorted by ruff's isort rules, standard library, third party, then the package (**checked**). Inside the
  package, modules import each other relatively, `from .._models import parse`
- Every module starts with `from __future__ import annotations`, except a package `__init__.py`, `_version.py` and the
  generated files (**checked**)

## Layout

| Path                                      | Holds                                                                    |
| ----------------------------------------- | ------------------------------------------------------------------------ |
| `src/statscc/__init__.py`                 | the public surface, every name listed in `__all__`                       |
| `src/statscc/_client.py`                  | `StatsCC` and `AsyncStatsCC`: options, resources, lifecycle              |
| `src/statscc/_transport.py`               | building a request, sending it with retries, reading the response        |
| `src/statscc/_retry.py`                   | which failures are retried and how long to wait                          |
| `src/statscc/_response.py`                | what a response says beyond its body: request id, rate limit, quota      |
| `src/statscc/_exceptions.py`              | the error classes and the mapping from status and kind                   |
| `src/statscc/_models.py`                  | building the generated models from JSON without refusing a response      |
| `src/statscc/_pagination.py`              | pages and how each list operation finds the next one                     |
| `src/statscc/_resource.py`                | the base of every resource and the `with_response` wrapper               |
| `src/statscc/_config_cache.py`            | the config cache, its options and background refresh                     |
| `src/statscc/_webhooks.py`                | Standard Webhooks signature verification                                 |
| `src/statscc/resources/`                  | one module per OpenAPI tag, the sync and async resource side by side     |
| `src/statscc/types/siege.py`              | the models, generated from `openapi/siege.json` and `openapi/slugs.json` |
| `src/statscc/types/params.py`             | each operation's parameters, generated the same way                      |
| `src/statscc/types/slugs.py`              | the slug types, generated from `openapi/slugs.json`                      |
| `src/statscc/types/config.py`             | `SiegeConfig` and its lookups, generated from `openapi/slugs.json`       |
| `src/statscc/types/webhooks.py`, `ids.py` | the webhook event bodies and the id aliases, written by hand             |
| `scripts/generate.py`                     | the generator of the four generated files                                |
| `scripts/style_check.py`                  | the blank-line rules ruff does not cover                                 |

This is the layout most typed Python API clients share: a `src/` package, private modules for the machinery,
`resources/` for the methods and `types/` for the models. Config and slugs follow `.agents/rules/sdk-config.md`.

- One job per module. A module whose name starts with an underscore is private, and only `statscc/__init__.py`,
  `statscc.types` and `statscc.resources` are public
- A private module has no `__all__`. A public one lists every name it exports in `__all__`, and its package's
  `__init__.py` re-exports it
- Inside a private module, a name other modules use goes without an underscore, and a name only its own module uses
  takes one, constants included
- A generated file changes only through its generator. To change a model, change `scripts/generate.py`, the OpenAPI
  document or `openapi/slugs.json`, then regenerate. CI fails when the committed files are stale (**checked**)

## Sync and async

- Every resource has a sync class and an `Async` class with the same methods, names and arguments, side by side in one
  module. A test holds the two surfaces equal (**checked** by `test_sync_and_async_clients_have_the_same_surface`)
- Everything that is not I/O is written once and shared: request building, response reading, retry decisions, error
  mapping, pagination rules and parsing. The sync and async copies differ only in `await` and in the types around it
- A list method returns a page through the base resource's `_page`, sync, or `_paginator`, async, never a fetch loop of
  its own

## Item order

- The module docstring, `from __future__ import annotations`, imports, `__all__`, constants, type aliases and
  `TypeVar`s, classes, then functions
- Functions and methods run top-down by call flow: the entry point first, helpers below in the order they are called. A
  class opens with its attributes and `__init__`, follows with its methods by call flow, and closes with the protocol
  methods such as `__iter__`, `__enter__` and `__repr__`
- No section-divider comments. The order is the structure

## Types

- mypy in strict mode over `src`, `tests` and `scripts`, and pyright in strict mode over `src` (**checked**). A type
  error is fixed in the types. Each checker reads only its own comments, `# type: ignore[code]` for mypy and
  `# pyright: ignore[rule]` for pyright, and each fails on one that silences nothing (**checked**). They appear only
  where a checker cannot follow code that is correct, such as a runtime class used as a type argument, and in a type
  test, where they mark a call that must be refused
- A slug is typed by its collection, `RankSlug` and not `str`, wherever it is a value of the API's: a response field, a
  lookup's argument, a constant. A request parameter takes `RankSlug | str`, so a caller can pass a literal
- In `src`, `object` for a value that enters untyped, such as a parsed JSON body, narrowed with `isinstance` on the
  spot, and `Any` only for a value whose type is computed at run time, such as the annotation `_models` validates
  against
- Reuse an existing type before inventing one: the generated model under its OpenAPI name, `httpx.Headers`,
  `httpx.Timeout`. A new public type needs a reason no existing one serves
- Let types document fields rather than a docstring that restates them. An attribute docstring says what the type
  cannot: a unit, a range, what `None` means, which config map a slug resolves against
- The package ships `py.typed`, and every public function, method and attribute is annotated (**checked**)

## Docstrings and comments

- Docstrings follow PEP 257 in the Google convention, a summary line ending in a period (**checked**). Every public
  module, class, function and method in `src` has one, `__init__` and the other dunder methods aside (**checked**). A
  private function gets one when its name and body leave something unsaid
- A method calling one API operation names it first, `` `GET /v2/profiles/{profile_id}`: the full profile. ``, then says
  what the route needs and raises that the reader cannot guess
- A `#` comment says what the code cannot show: why it exists, an edge case, a unit, a trap. It never narrates the line
  below it, defends a choice against the alternatives, or describes code that was replaced
- A `#` comment uses no em dash, en dash or semicolon, and its last sentence ends without a period, as in every stats.cc
  repo. A docstring is rendered documentation and keeps its periods
- **Nothing in the code refers to a plan or to the tooling it was written with.** No issue or decision id, no planning
  document, no agent, plugin or skill name. A reader has the code, the OpenAPI document and the public standards it
  follows, such as Standard Webhooks, so write the reason itself
- American English in identifiers, docstrings, comments and messages

## Errors and secrets

- Everything the SDK raises on purpose is a `StatsCCError`. A caller's mistake that no request could fix, such as an
  empty secret list, raises `ValueError` or `TypeError`
- An error message names what went wrong and never carries the API key, a webhook secret or a request body
- A class holding a secret keeps it out of its `repr`, `field(repr=False)` on a dataclass
- `except` names the exceptions it handles (**checked**). An exception raised while handling another is chained with
  `from`, or with `from None` when the first one only adds noise
- Logs go through `logging.getLogger("statscc")` at debug level, a static message with context under `extra`, and the
  caught error under `err` (**checked** for formatting by ruff's `G` rules). The SDK never prints (**checked**)

## Dependencies

- Runtime dependencies are `httpx`, `pydantic` and `typing-extensions`, each with a floor and a ceiling below its next
  major version. A new one needs a reason the standard library and these three cannot serve
- Focused, well-maintained packages over hand-rolled code for anything with a standard, such as `email.utils` for an
  HTTP date and `hmac.compare_digest` for a signature
- Development tools are pinned by `uv.lock`, and CI installs with `uv sync --locked`

## Tests

`.agents/rules/testing.md` applies. In this package:

- A test runs the real client against `FakeAPI` in `tests/helpers.py`, an `httpx.MockTransport` passed as `http_client`,
  and checks what a developer sees: the request sent, the value returned, the error raised. A private function is called
  directly only for what the public surface cannot pin exactly, such as `backoff`'s jitter or an HTTP date in
  `Retry-After` measured from `now`
- A response comes from the document first, through `tests/document.py`: `example_body` for an operation's 200 and
  `example_error` for a documented error. A list walk sets only the fields the walk reads, such as `pagination.page`.
  What the document lacks is a captured response in `tests/fixtures/responses/`, and a webhook request is a real
  delivery from stats.cc, or a sample body written to the event's documented shape, in `tests/fixtures/webhooks/`
- Every documented 200 response validates against its generated model with no fallback (**checked** by
  `tests/test_resources.py`), and every operation in the document has a case there (**checked** by
  `test_every_operation_in_the_document_has_a_method`)
- No test sleeps. The `sleeps` fixture in `tests/conftest.py` replaces `time.sleep` and `asyncio.sleep`, the way fake
  timers do, and records each wait. Nothing inside `statscc` is patched
- Every Python sample in the README runs in `tests/test_readme.py`, in order, against a local HTTP server answering each
  route with its documented response. A name a sample leaves to the reader, such as `profile_id`, is filled in there
- A test reads as documentation: its name states the behavior, `test_never_retries_quota_exceeded`, and its body shows
  the input and the expected result with no logic of its own
- Tests run on every Python version `pyproject.toml` lists, in CI's matrix

## Commands

Run from the repo root. moon runs the same tasks in CI, and `bun moon tasks python` lists them all:

```sh
bun moon run python:setup       # create the environment from uv.lock
bun moon run python:generate    # regenerate the types, python:generate-check to only compare
bun moon run python:fix         # ruff's fixes, the missing blank lines, then ruff format
bun moon run python:lint        # ruff check, ruff format --check and the blank-line check
bun moon run python:typecheck   # mypy and pyright
bun moon run python:test        # pytest
bun moon run python:check       # all of the above and the build, as CI runs them
```
