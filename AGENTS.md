# For agents working in this repository

This repository is a prescribed architecture for a Rust service and the smallest service that
shows it: a pure core, one atomic commit per command, and a store chosen in `main()` (SQLite
here). You are either extending it or building a service from it.

## The three things to know

1. **Run `just check` before and after every change.** It takes seconds and runs every gate:
   formatting, lints, tests, the role matrix, core purity and ids. Fix the code, never the gate; `docs/architecture/process.req.md`
   (`arch-tsu`) says which edits to a test are legitimate.
2. **A feature is a new instance of a primitive at the lowest tier that fits.** Record,
   Lifecycle, Command, Query, Consumer, Port and adapter; most CRUD features stay at Tier 0
   (`docs/architecture/core.req.md`). The examples are `domain/src/contact.rs` (Tier 0),
   `task.rs` (Tier 1) and `payment.rs` with `shipment.rs` (Tier 2).
3. **When a rule blocks you, stop and report the rule id.** Do not add an `allow`, a comment, a
   second write path, a dependency or a crate to get past it.

## Where to read

| You need to | Read |
|---|---|
| start a new service from this repository | `README.md`, "Start a service from it" |
| add a feature | `docs/how-to/add-a-feature.md` |
| understand a rule a gate named | `docs/architecture/` (ids look like `arch-0yc`; `grep -rn 'arch-0yc' docs/architecture`) |
| read the rules whole | `docs/architecture/*.req.md` in this order: core, edges, process. Text outside a `##` rule is orientation |
| know the standing rules for how to work (verification, tests, commits) | `CLAUDE.md` |

## Conventions

- No comments. Names and types carry the meaning; a contract goes in a doc comment as EARS.
- Explicit types on signatures, fields, constants, and locals whose type is not on the right-hand side.
- No wildcard arm on an enum; no `unwrap` or `expect` outside tests; no `unsafe`.
- The core (`domain`) does no I/O, reads no clock, runs no async, and depends on `serde` only.
- Tests have no loops or branches; cover zero, one and many.
- Commits: `<scope>: <what>; <why>`. One move per commit, `just check` green at each.
- Keep every source and document file under 20 KB, so it can be read whole; split by area.

## Mutation testing is not your job

`just check` is the whole working loop. `cargo mutants` on the core runs in continuous
integration, after the fact, and never blocks a change. Do not run it while working, and do
not wait for it.
