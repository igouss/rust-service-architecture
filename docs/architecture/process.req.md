---
prefix: arch
---

# Process: gates and specification

Rungs, strongest first: compile (the type system, Cargo), graph (`hex-lint`, `effect-audit`
manifests), lint (workspace lints, the `effect-audit` scan), review. Each criterion states its rung;
a rule with no gate is exempt, and what a gate misses is in the gap ledger.
## `arch-ajd` Every gate shall run in one command, in seconds
verification: exempt
verification-reason: no check is kept in the reference implementation

`just check`: formatting, lints, the role matrix, core purity and ids. Green before every commit. `hex-lint`, `effect-audit` and `req` are
installed at a pinned 40-character `--rev`; a pin moves only as its own change.

## `arch-4za` The workspace lints shall be set in the root manifest

`unsafe_code = "forbid"`, `unused_must_use = "deny"`, clippy `wildcard_enum_match_arm`,
`unwrap_used`, `expect_used` denied, with no `allow` anywhere.

### Acceptance

- `arch-4za.1` Every build applies the lints (lint).

## `arch-tsu` Escapes shall go through the ledgers only

`hex-lint`'s exceptions file (per edge, with ticket and reason) and `// fc-allow: <reason>`. Never
an `allow`, a lint level, a role relabel or a `pure-deps` entry to pass a task.

### Acceptance

- `arch-tsu.1` `hex-lint` fails on a stale exception (graph).

## `arch-yod` The gap ledger shall list what each built gate misses
verification: exempt
verification-reason: review only; no gate is built

| Gap | Today |
|---|---|
| an event carries what was decided | review |
| no query result enters a write as proof of uniqueness | review |
| purity of `app`, where consumers and folds are wired | `domain` only |
| a wildcard nested in a variant (`Err(_)`) | review |
| a store driver as an external dependency of `app` | review; the role matrix sees internal edges only |
| lifecycle names unique in a service | review |
| the application exposing its store, or a read generic over lifecycles | review |
## `arch-dn0` The operator shall draft the skeleton and agents only the bodies
verification: exempt
verification-reason: review only; no gate is built

The operator drafts the tier, the state, event and refusal enums, command structs, refined
types, signatures, EARS contracts and the transition table; port traits are the operator's too.
Agents write bodies inward-out: `domain`, then `app`, then adapters; the operator
reviews `main()`. An agent that thinks the skeleton wrong stops and proposes the change.

## `arch-0d2` A contract shall be EARS clauses
verification: exempt
verification-reason: no check is kept in the reference implementation

In the doc comment of the item it binds, the only comment allowed: "While the account is
`Active`, when `Close` is decided, `decide` shall emit `Closed`." "If the account is `Closed`,
then `decide` shall refuse with `AlreadyClosed`."

## `arch-0id` Invariants shall live in a req document with minted ids

One `##` requirement per invariant with `### Acceptance` criteria that each name their check.
`req mint` assigns ids; never by hand. A service adds its own documents beside these.

### Acceptance

- `arch-0id.1` The `req check` run exits 0 (`just check`).

## `arch-0bz` An agent shall stop and report when a rule blocks a task
verification: exempt
verification-reason: review only; no gate is built

Report the rule id and the alternatives; never violate it silently or abandon the task
silently. These are the operator's decision, never an agent's: event sourcing or split read and write
stores; a non-tokio runtime or an effect system; an ORM or `Repository<T>`; typestate on stored
types; a broker, workflow engine or service split; a cache or shared mutable state; a crate without a trigger; any `allow` that silences a gate.
