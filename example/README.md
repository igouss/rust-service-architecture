# Example service

A skeleton service built to the rules of rust-service-architecture (ids `arch-…`): one
feature per tier, each cut to the shapes the rules name. It illustrates the architecture; where it
and the rules disagree, the rules win.

| Tier | Feature | What it shows |
|---|---|---|
| 0 Record | `contacts` | port methods named for the use case and held by the routes, a create under a caller-chosen id, a unique email |
| 1 Lifecycle | `tasks` | a state `enum`, a pure `decide` and `evolve`, one atomic commit, a unique title claim, an idempotency key |
| 2 Process | `payments` → `shipping` | a request performed by a gateway through the outbox, its reply as a command, an event consumer changing another stream |

## Run it

```sh
just check        # formatting, lints, the layout, the role matrix, core purity
just run          # the server on http://127.0.0.1:3000
```

## The layout

`crates/` holds what every feature shares; `features/<f>/` holds one crate per role a feature uses,
named `<f>-<directory>`.

| Crate | Role | Holds |
|---|---|---|
| `crates/domain` | domain | `Lifecycle`, `Command`, `Consumer`, `Step`, `Claim`, `Id`, `Moment`; no I/O, no async, `serde` only |
| `crates/ports` | port and adapter | the store and gateway traits, `StoreError` |
| `crates/app` | use case | `Application`, the only holder of the store: `handle` (load, decide, commit, retry on conflict), `load`, `relay`, `consume` |
| `crates/http-kit` | driving kit | the router layers, the one error-to-status mapping, `Idempotency-Key` |
| `crates/sqlite-kit` | driven kit | the connection, the schema of the machinery, the store |
| `crates/server` | composition root | wiring every feature, the relay loop, graceful shutdown |
| `features/<f>/domain` | domain | the feature's records, lifecycles, commands, consumers, refined types |
| `features/<f>/ports` | port and adapter | the feature's own port and view types (Tier 0) |
| `features/<f>/app` | use case | from Tier 1: `UseCase`, the feature's methods named for the use case, running its consumers |
| `features/<f>/http` | driving adapter | the feature's routes and DTOs |
| `features/<f>/sqlite` | driven adapter | the feature's own tables and port implementation (Tier 0) |

Another store is another kit and one store crate per Tier 0 feature. To install the git hooks
(`arch-ajd`, `arch-049`): `just hooks`.
