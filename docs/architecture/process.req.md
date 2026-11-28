---
prefix: arch
---

# Process: gates and specification

Rungs, strongest first: compile (the type system, Cargo), graph (`hex-lint`, `effect-audit`
manifests), lint (workspace lints, the `effect-audit` scan, the source scans named here), hook (a
git hook that refuses the commit), review. Each criterion states its rung;
a rule with no gate is exempt, and what a gate misses is in the gap ledger.
## `arch-ajd` Every gate shall run in one command, in seconds
verification: exempt
verification-reason: no check is kept in the reference implementation

`just check`: formatting, lints, the role matrix, core purity, the source scans and ids. Green
before every commit: a pre-commit hook runs it and refuses the commit on red (hook). `hex-lint`,
`effect-audit` and `req` are installed at a pinned 40-character `--rev`; a pin moves only as
its own change.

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
| an edge into a kit | the kits are tagged as adapters and each edge into one is a `hex-lint` exception, until `hex-lint` has the `driving-kit` and `driven-kit` roles (`hex-lint-kit-roles-22p`) |
| a driving adapter or `main()` calling the application's generic `handle` or `load` instead of a feature's use case | review |
| the application exposing its store | review |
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

In the doc comment of the item it binds (`arch-mqj`): "While the account is
`Active`, when `Close` is decided, `decide` shall emit `Closed`." "If the account is `Closed`,
then `decide` shall refuse with `AlreadyClosed`."

## `arch-mqj` Source shall carry no comment but a directive, an escape or a contract
verification: exempt
verification-reason: the scan is built in a service, not here

Names and types carry the what; a why the code cannot show goes in the service's documents.
What survives: a toolchain directive, `// fc-allow: <reason>` (`arch-tsu`), and a doc comment
on the item it binds holding EARS clauses (`arch-0d2`) or a test's `Covers:` line. A scan in
`just check` lexes every source file, so a `//` inside a string is not a comment, and fails on
any other comment (lint).

## `arch-n6d` A test shall have cyclomatic complexity 1
verification: exempt
verification-reason: the scan is built in a service, not here

A looping test has bugs of its own and hides which case failed: one case per test. A scan in
`just check` parses every `#[test]` function and fails on `if`, `match`, `for`, `while`,
`loop`, `&&` or `||` in its body (lint).

## `arch-049` A commit message shall be a Scoped Commit
verification: exempt
verification-reason: the hook is installed in a service, not here

`<scope>: <description>` ([Scoped Commits](https://scopedcommits.com/)): the scope is the area
changed, never a type such as `feat` or `fix`. A commit-msg hook refuses a subject that does
not match `^[a-z0-9-]+(, [a-z0-9-]+)*: ` or whose scope is a type (hook).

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
