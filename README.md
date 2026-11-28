# rust-service-architecture

A prescribed architecture for Rust business services, and the smallest working service that
shows each of its concepts. Written to be read and followed by AI coding agents; if you are
one, read [`AGENTS.md`](AGENTS.md) first.

The rules are in [`docs/architecture/`](docs/architecture/): `core`, `edges`, `process`,
about 24 KB together. To add a feature, follow [`docs/how-to/add-a-feature.md`](docs/how-to/add-a-feature.md).

## The idea

Decisions are pure functions; effects happen at the edge. Complexity is spent only where
business rules live, so a feature gets the lowest tier that fits it:

| Tier | Example here | What it shows |
|---|---|---|
| 0 Record | contacts | plain CRUD: port methods named for the use case, a unique email, `If-Match` versions |
| 1 Lifecycle | tasks | a state `enum`, a pure `decide` and `evolve`, one atomic commit, a unique title claim, idempotency keys |
| 2 Process | payments → shipments | a request performed by a gateway through the outbox, its reply as a command, an event consumer changing another stream |

The stored state is the truth; events go to an outbox for consumers. No event sourcing.

## Run it

```sh
just check        # every gate, in seconds
just run          # the server on http://127.0.0.1:3000
```

`TASKS_DATABASE`, `TASKS_LISTEN`, `TASKS_DURABILITY` (`full` or `normal`) and
`TASKS_RELAY_ATTEMPTS` override the defaults. A session, with `K` any UUID:

```sh
curl -X POST localhost:3000/contacts -H 'content-type: application/json' -H "idempotency-key: $K" -d '{"name":"Ada","email":"ada@example.com"}'
curl -X PATCH localhost:3000/contacts/$K -H 'content-type: application/json' -H 'if-match: 1' -d '{"name":"Ada L"}'
curl -X POST localhost:3000/payments -H 'content-type: application/json' -H "idempotency-key: $K" -d '{"amount_cents":500}'
curl -X POST localhost:3000/payments/$K/capture -H 'content-type: application/json' -d '{"amount_cents":400}'
curl localhost:3000/payments/$K     # Charging, then Charged once the relay has run
curl localhost:3000/shipments/$K    # shipped: true
```

## The crates

| Crate | Role | Holds |
|---|---|---|
| `domain` | domain | records, lifecycles, commands, refined types; no I/O, no async, `serde` only |
| `ports` | port and adapter | the store, contacts, gateway and consumer traits, the store conformance suite (`test-util`) |
| `app` | use case | `Application`, the only holder of the store: `handle` (load, decide, commit, retry on conflict), `relay`, `consume`, reads named for the use case; the shipping consumer |
| `adapter-sqlite` | driven adapter | the store, passing every conformance clause |
| `adapter-http` | driving adapter | axum routes, DTOs, the one error-to-status mapping |
| `server` | composition root | settings, wiring, the relay loop, graceful shutdown |

Another store is another adapter crate that passes the same conformance suite; nothing else
changes.

## Licence

MIT or Apache-2.0, at your option.
