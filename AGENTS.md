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
3. **When a rule blocks you, stop and report the rule id** (`arch-0bz`). The only escapes are
   `arch-tsu`'s ledgers.

## Where to read

| You need to | Read |
|---|---|
| add a feature | `docs/how-to/add-a-feature.md` |
| understand a rule a gate named | `docs/architecture/` (ids look like `arch-0yc`; `grep -rn 'arch-0yc' docs/architecture`) |
| read the rules whole | `docs/architecture/*.req.md` in this order: core, edges, process. Text outside a `##` rule is orientation |
| know the standing rules for how to work (verification, judgement, moves) | [`docs/working-rules.md`](docs/working-rules.md) |

## Early feedback
Stop and file a question instead of implementing when the task needs any of the following and did not itself ask for it:

- changing or removing an existing port signature, or an existing variant or field of a domain type. Adding a variant, a command or a type for the feature the task asks for is the expected path, not a stop.
- adding a dependency to the core or the ports, or an edge the role matrix forbids. A dependency inside an adapter or the composition root is yours to choose; list it in the report.
- adding persisted state the spec doesn't name. State local to a request or to an adapter is yours to choose; list it in the report.

Force: without the three exemptions an agent either stops on every feature, or learns to read past the rule.
