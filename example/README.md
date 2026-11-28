# Example service

A skeleton service built to the rules of rust-service-architecture (ids `arch-…`): one
feature per tier, each cut to the shapes the rules name. It illustrates the architecture; where it
and the rules disagree, the rules win.

| Tier | Feature | What it shows |
|---|---|---|
| 0 Record | contacts | port methods named for the use case, a create under a caller-chosen id, a unique email |
| 1 Lifecycle | tasks | a state `enum`, a pure `decide` and `evolve`, one atomic commit, a unique title claim, an idempotency key |
| 2 Process | payments → shipments | a request performed by a gateway through the outbox, its reply as a command, an event consumer changing another stream |

## Run it

```sh
just check        # formatting, lints, the role matrix, core purity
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
