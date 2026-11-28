---
prefix: arch
---

# Process: gates, tests, specification and ADRs

Rungs, strongest first: compile (the type system, Cargo), graph (`hex-lint`, `effect-audit`
manifests), lint (workspace lints, the `effect-audit` scan), review. Each rule states its rung;
a rule whose gate is not built is in the gap ledger.
## `arch-ajd` Every gate shall run in one command, in seconds
verification: exempt
verification-reason: no check is kept in the reference implementation

`just check`: `cargo fmt --check`, clippy with warnings denied, `cargo test`, `hex-lint`,
`effect-audit --require-domain --strict`, `req check`. Green before every commit. Mutation testing (`cargo mutants` on
`domain`) runs in CI only, never in the working loop. `hex-lint`, `effect-audit` and `req` are
installed at a pinned 40-character `--rev`; a pin moves only as its own change.

## `arch-4za` The workspace lints shall be set in the root manifest

`unsafe_code = "forbid"`, `unused_must_use = "deny"`, clippy `wildcard_enum_match_arm`,
`unwrap_used`, `expect_used` denied; tests exempt through the clippy configuration and one
`#![allow(clippy::expect_used, clippy::panic)]` per integration test file, the only `allow`.

### Acceptance

- `arch-4za.1` Every build applies the lints (lint); review rejects any other silencing attribute (review).

## `arch-tsu` Escapes shall go through the ledgers only

`hex-lint`'s exceptions file (per edge, with ticket and reason) and `// fc-allow: <reason>`. Never
an `allow`, a lint level, a role relabel, a `pure-deps` entry or a weakened test to pass a task. A
test is weakened when an assertion is removed or its expectation changed to match behaviour
nobody asked for; an edit a type change forces, a new assertion, or an expectation the task
asks for is not, and is named in the commit.

### Acceptance

- `arch-tsu.1` `hex-lint` fails on a stale exception (graph).

## `arch-yod` The gap ledger shall list every rule whose gate is not built
verification: exempt
verification-reason: review only; no gate is built

| Gap | Today |
|---|---|
| each public item of `domain` and `app` is a primitive | review |
| a feature's shape matches its declared tier | review |
| an event carries what was decided | review |
| no query result enters a write as proof of uniqueness | review |
| purity of `app`, where consumers and folds are wired | `domain` only |
| a wildcard nested in a variant (`Err(_)`) | review |
| a store driver as an external dependency of `app` | review; the role matrix sees internal edges only |
| a test that runs one conformance clause against a truly parallel writer | review; `#[tokio::test]` is single-threaded |
| a new conformance clause missing from its macro | review; the macro lists clauses by hand |
| lifecycle `NAME`s unique in a service | review |

## `arch-844` Each layer shall be tested in its own form

| Layer | Form | Asserts |
|---|---|---|
| `domain` | given state, when command, then step or refusal; property tests for invariants | one test per EARS clause; every cell of the transition table |
| stored encodings | one assertion per variant | the JSON |
| `app` | through `app::handle` against SQLite in memory | resulting state, outbox, answers; never call sequences |
| store adapter | the conformance suite against the real store, plus round trips of mapped types | each port clause |
| `adapter-http` | a few route tests | parsing and the status mapping |

A test is written first and seen failing. Its cyclomatic complexity is 1; it covers zero, one and
many. A test that still passes when its rule is broken is deleted.

### Acceptance

- `arch-844.1` The `test` recipe passes.

## `arch-dn0` The operator shall draft the skeleton and agents only the bodies
verification: exempt
verification-reason: review only; no gate is built

The operator drafts the tier, the state, event and refusal enums, command structs, refined
types, signatures, EARS contracts and the transition table; port traits are the operator's too.
Agents write bodies and tests inward-out: `domain`, then `app`, then adapters; the operator
reviews `main()`. An agent that thinks the skeleton wrong stops and proposes the change.

## `arch-0d2` A contract shall be EARS clauses, one test per clause
verification: exempt
verification-reason: no check is kept in the reference implementation

In the doc comment of the item it binds, the only comment allowed: "While the account is
`Active`, when `Close` is decided, `decide` shall emit `Closed`." "If the account is `Closed`,
then `decide` shall refuse with `AlreadyClosed`." Each clause is one test named after it.

## `arch-0id` Invariants shall live in a req document with minted ids

One `##` requirement per invariant with `### Acceptance` criteria that each name their check.
`req mint` assigns ids; never by hand. A service adds its own documents beside these.

### Acceptance

- `arch-0id.1` The `req check` run exits 0 (`just check`).

## `arch-0bz` An agent shall stop and report when a rule blocks a task

Report the rule id and the alternatives; never violate it silently or abandon the task
silently. These need an ADR (context, the rule broken, the decision, its consequences, the gate
for the new state) and are never an agent's own call: event sourcing or split read and write
stores; a non-tokio runtime or an effect system; an ORM or `Repository<T>`; typestate on stored
types; a broker, workflow engine or service split; a cache or shared mutable state; a mocking
framework; a crate without a trigger; any `allow` that silences a gate.

### Acceptance

- `arch-0bz.1` The `roles` recipe (graph); review of task reports (review).
