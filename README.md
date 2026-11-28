# rust-service-architecture

A prescribed architecture for Rust business services, and a skeleton service that illustrates
it: one feature per tier, each cut to the shapes the rules name. Written to be read and
followed by AI coding agents; if you are one, read [`AGENTS.md`](AGENTS.md) first.

The rules are in [`docs/architecture/`](docs/architecture/): `core`, `edges`, `process`.
To add a feature, follow [`docs/how-to/add-a-feature.md`](docs/how-to/add-a-feature.md).

## The idea

Decisions are pure functions; effects happen at the edge. Complexity is spent only where
business rules live, so a feature gets the lowest tier that fits it:

| Tier | Example here | What it shows |
|---|---|---|
| 0 Record | contacts | port methods named for the use case, a create under a caller-chosen id, a unique email |
| 1 Lifecycle | tasks | a state `enum`, a pure `decide` and `evolve`, one atomic commit, a unique title claim, an idempotency key |
| 2 Process | payments → shipments | a request performed by a gateway through the outbox, its reply as a command, an event consumer changing another stream |

The stored state is the truth; events go to an outbox for consumers. No event sourcing.

## Run it

```sh
just check        # every gate, in seconds
just run          # the server on http://127.0.0.1:3000
```

## The crates

| Crate | Role | Holds |
|---|---|---|
| `domain` | domain | records, lifecycles, commands, refined types; no I/O, no async, `serde` only |
| `ports` | port and adapter | the store, contacts, gateway and consumer traits |
| `app` | use case | `Application`, the only holder of the store: `handle` (load, decide, commit, retry on conflict), `relay`, `consume`, reads named for the use case; the shipping consumer |
| `adapter-sqlite` | driven adapter | the store |
| `adapter-http` | driving adapter | axum routes, DTOs, the one error-to-status mapping |
| `server` | composition root | wiring, the relay loop, graceful shutdown |

Another store is another adapter crate.

## Licence

MIT or Apache-2.0, at your option.
