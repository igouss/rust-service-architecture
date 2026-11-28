---
prefix: arch
---

# Enforcement, tests and agent rules

Tiers, strongest first: T1 the compiler and Cargo (violating code cannot be expressed); T2 a
check on the crate graph (`hex-lint`, `effect-audit` manifest checks); T3 a source lint
(workspace lints, the clippy configuration, the `effect-audit` scan); T4
review. A rule's tier states what enforces it today. A claimed tier with no running gate is a defect in these
documents.

## `arch-ajd` Each gate shall run in one command, in seconds, and say how to fix what it flags
verification: exempt
verification-reason: no check is kept in the reference implementation

`just check` runs every gate below and must be green before a commit.

| Recipe | Gate | Covers |
|---|---|---|
| `fmt` | `cargo fmt --check` | one layout, so a diff shows only the change |
| `clippy` | workspace lints, warnings denied | wildcard arms, `unwrap`, dropped outcomes, `unsafe` |
| `test` | `cargo test` | behaviour, through the real store adapters |
| `roles` | `hex-lint` | the role matrix and the context axis |
| `purity` | `effect-audit --require-domain --strict` | no I/O, clock, async or unvouched dependency in the core |
| `ids` | `req check` | the requirement ids and their projection are current |

`just postgres` runs the Postgres adapter's lints and tests against the server that
`STORE_POSTGRES_URL` names, and `just postgres-local` starts a throwaway one for it. Neither is
in `just check`, which needs no server; the `postgres` job in continuous integration runs the
first on every change.

## `arch-mov6` The gate tools shall be installed at a pinned revision
verification: exempt
verification-reason: no check is kept in the reference implementation

`hex-lint`, `effect-audit` and `req` are gates this repository does not hold; continuous
integration builds them with `cargo install --git`. With no revision, each run builds whatever
their default branch holds that day, so a change to a tool can turn a commit red, or green, that
nobody changed, and a green no longer says which gate passed it. Each such install names a full
40-character commit with `--rev`. A pin moves only as its own change, with `just check` run
against the new binaries first.


## `arch-4za` The workspace lints shall be set in the root manifest

`unsafe_code = "forbid"`, `unused_must_use = "deny"`, and clippy's `wildcard_enum_match_arm`,
`unwrap_used` and `expect_used` denied, with tests exempt: the clippy configuration exempts test functions,
and an integration test file opens with `#![allow(clippy::expect_used, clippy::panic)]` for its
helpers. That attribute, in an integration test file, is the one `allow` this repository accepts.

### Acceptance

- `arch-4za.1` Every build applies the lints (T3); review rejects any other silencing attribute (T4).

## `arch-tsu` Escapes shall go through the ledgers only

The sanctioned escapes are `hex-lint`'s exceptions file (per edge, with ticket and reason; a
stale entry fails) and `effect-audit`'s `// fc-allow: <reason>`. Never weaken a gate anywhere
else (an allow attribute, a lint level, a role relabel, a `pure-deps` entry, a weakened test) to
make a task pass; a gate change is its own task.

A test is weakened when an assertion it made is removed or its expected value is changed to
match new behaviour nobody asked for. A test is not weakened by an edit a type change forces (a
new field in a struct literal, a new variant in a match), by a new assertion, or by a changed
expectation that the task itself asks for; name such edits in the commit.
### Acceptance

- `arch-tsu.1` The `hex-lint` run fails on a stale exception (T2).

## `arch-yod` The gap ledger shall list every rule whose gate is not built
verification: exempt
verification-reason: review only (T4); no gate is built

| Gap | Rule | Today |
|---|---|---|
| a lint that every public item of `domain` and `app` is a named primitive | [`arch-u8nl`](structure.req.md) | review |
| a check that a crate's role matches its shape | [`arch-4xd`](structure.req.md) | review |
| a check that a struct stored only as a field (a refined type) is pinned | [`arch-btw1`](core.req.md) | review |
| banned calls and purity in `app`, where policies and queries live | [`arch-zhm`](core.req.md) | `domain` only |
| a wildcard nested in a variant (`Err(_)`), or in a tuple pattern outside `domain` and `app` | [`arch-j0k`](core.req.md) | review |
| a guard on a weakened test, and on whether a recorded gate edit weakens it | [`arch-tsu`](enforcement.req.md) | review |
| a check that an event carries what was decided, not the state after it | [core](core.req.md) | review |
| a check that no query result enters a command as proof of uniqueness | [core](core.req.md) | review |
| a check that forgettable state with unbounded keys is not a lifecycle | [adapters](adapters.req.md) | review |
| a check that a refined type's stored rule and its rule for new input share no code | [`arch-v9j1`](core.req.md) | review |
| a check that a stream id is built with its lifecycle written out | [`arch-tx8f`](ports.req.md) | review; `StreamId::new` with no annotation takes the lifecycle of the call it is passed to |
| a compile-time check that no two lifecycles and no two projections share a `NAME` | [`arch-1bmf`](core.req.md) | review |
| a check that only the relay closes a request with nothing applied (`Unit::strand`) | [`arch-s6q`](ports.req.md) | review; the method is public |
| an idempotency key on the page's own forms | [`arch-59ap`](adapters.req.md) | not built; a request without a key is not safe to repeat |

### Acceptance

- `arch-yod.1` Review checks that a rule added with a review-only criterion adds a row here (T4).

## `arch-844` Each layer shall be tested in its own form

- Core: given facts, when a command or a reaction, then facts or a refusal; one test per EARS clause, calling `decide` or `react` directly. A projection is tested as a fold: given a row and a fact, then a row.
- Stored encodings: one assertion per variant in the stored-encoding test of each lifecycle crate.
- Shell: use cases through `app::handle` against an in-memory SQLite store, asserting on states, read models, the outbox and the rejections.
- Store adapter: its own tests for what only that store shows (for SQLite, a reopened file and a corrupt row).

A test's cyclomatic complexity is 1: no loop and no branch. Test zero, one and many.

### Acceptance

- `arch-844.1` The `test` recipe passes.

## `arch-7iz` Every rule shall map to a test or a gate
verification: exempt
verification-reason: review only (T4); no gate is built

A rule with no check is flagged in the gap ledger, not trusted. The mapping is checked
mechanically or by a human, never self-attested by the agent that did the work.

### Acceptance

- `arch-7iz.1` Review (T4).

## `arch-0bz` An agent shall stop and report when a rule blocks a task

Before adding a dependency, check the role matrix (`hex-lint explain <role>`). Before creating
a crate, give it a role and a context in the same commit. When a rule blocks the change, report
the rule's id and the alternatives; never violate it silently and never abandon the task
silently. Cite rules by id in commits and reports.

### Acceptance

- `arch-0bz.1` The `roles` recipe (T2); review of task reports (T4).
