# For agents working in this repository

This repository is a prescribed architecture for a Rust service: a pure core, one atomic commit
per command, and a store chosen in `main()`. You are either extending it or applying it to a
service, new or existing.

## The three things to know

1. **Run `just check` before and after every change.** Here it checks the requirement ids; in a
   service it runs every gate `arch-ajd` names. Fix the code, never the gate (`arch-tsu`).
2. **A feature is a new instance of a primitive at the lowest tier that fits.** Record,
   Lifecycle, Command, Query, Consumer, Port and adapter; most CRUD features stay at Tier 0
   (`docs/architecture/core.req.md`).
3. **When a rule blocks you, stop and report the rule id.** Do not add an `allow`, a comment, a
   second write path, a dependency or a crate to get past it.

## Where to read

| You need to | Read |
|---|---|
| add a feature | `docs/how-to/add-a-feature.md` |
| understand a rule a gate named | `docs/architecture/` (ids look like `arch-0yc`; `grep -rn 'arch-0yc' docs/architecture`) |
| read the rules whole | `docs/architecture/*.req.md` in this order: core, edges, process. Text outside a `##` rule is orientation |
| know the standing rules for how to work (verification, commits) | `CLAUDE.md` |

## Conventions

- No comments. Names and types carry the meaning; a contract goes in a doc comment as EARS.
- Explicit types on signatures, fields, constants, and locals whose type is not on the right-hand side.
- No wildcard arm on an enum; no `unwrap` or `expect`; no `unsafe`.
- The core (`domain`) does no I/O, reads no clock, runs no async, and depends on `serde` only.
- Commits: `<scope>: <what>; <why>`. One move per commit, `just check` green at each.
- Keep every source and document file under 20 KB, so it can be read whole; split by area.
