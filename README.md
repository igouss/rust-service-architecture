# rust-service-architecture

A prescribed architecture for Rust business services. Written to be read and followed by AI
coding agents; if you are one, read [`AGENTS.md`](AGENTS.md) first.

The rules are in [`docs/architecture/`](docs/architecture/): `core`, `edges`, `process`.
To add a feature, follow [`docs/how-to/add-a-feature.md`](docs/how-to/add-a-feature.md).

## The idea

Decisions are pure functions; effects happen at the edge. Complexity is spent only where
business rules live, so a feature gets the lowest tier that fits it:

| Tier | Use when | Shape |
|---|---|---|
| 0 Record | only field validation and uniqueness apply | a refined record; port methods named for the use case |
| 1 Lifecycle | transitions, approvals, rules relating fields over time | a state `enum`, pure `decide` and `evolve`, one atomic commit |
| 2 Process | spans streams, external systems or time | a lifecycle fed by consumers of events and gateway replies |

The stored state is the truth; events go to an outbox for consumers. No event sourcing.

## The repository

| Path | Holds |
|---|---|
| `docs/architecture/*.req.md` | the rules, one `##` requirement each, with minted ids |
| `.req/ids/`, `requirements.toon` | the id registry and the projection `req check` keeps current |
| `docs/how-to/` | procedures that apply the rules |

## Check

```sh
just check        # the requirement ids and their projection
```

## Licence

MIT or Apache-2.0, at your option.
