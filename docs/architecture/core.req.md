---
prefix: arch
---

# Core: tiers, crates and the domain

For Rust business services: one deployable over whatever store fits the data (SQLite,
Postgres, a document or key-value store; a warehouse or search index for derived data). Three
principles: decisions are pure functions and effects happen at the edge; complexity is spent
only where business rules live, so CRUD stays plain; a rule is enforced by the compiler first,
a gate second, review last. Precedence: gate output, then these documents, then judgement; but a
crate or port no force earns is cut whatever layout these documents name (`cm-xrl`).

## `arch-z6nk` Each feature shall declare its tier, start at the lowest that fits, and be promoted only by its own commit
verification: exempt
verification-reason: review only; no gate is built

| Tier | Use when | Shape |
|---|---|---|
| 0 Record | only field validation and uniqueness apply | a refined record; port methods named for the use case |
| 1 Lifecycle | transitions, approvals, rules relating fields over time | a state `enum`, pure `decide` and `evolve`, the machinery |
| 2 Process | spans streams, external systems or time | a lifecycle fed by consumers of events and gateway replies |

A spec without a tier is a question, never an assumption upward. A process with three sequential
gateway calls that need compensation, or more than one deadline, goes to the operator as a
durable-workflow question (`arch-0bz`). Promotion is a refactor commit
with no behaviour change, before the feature commit. Most CRUD features stay at Tier 0.

## `arch-eeyh` The stored state shall be the truth, and event sourcing shall be the operator's decision
verification: exempt
verification-reason: review only; no gate is built

The next decision loads the stored state. Events go to the outbox to reach consumers, not to
rebuild state. Audit history is not a reason for event sourcing; event sourcing, split
read and write stores and a workflow engine are each the operator's decision (`arch-0bz`).

## `arch-4xd` Each crate shall declare one role and one bounded context

`[package.metadata.hex-arch]` `role` and `context`, in `hex-lint`'s vocabulary (`kernel`,
`domain`, `port-and-adapter`, `usecase`, `driving-kit`, `driven-kit`, `driving-adapter`,
`driven-adapter`, `infra`, `composition-root`). The machinery in `crates/` is context
`"shared"`; a feature's crates and `server` take the service's bounded context. `kernel` holds
types two contexts share (`arch-yr1`).

### Acceptance

- `arch-4xd.1` `hex-lint` aborts on a missing or unknown role (graph, `just check`).

## `arch-jxh` Every dependency edge shall conform to the role matrix

Inward only, the same in every feature: `ports` → `domain`; `app` → `domain`, `ports`; a driving
kit → `domain`, `ports`, `app`; a driven kit → `domain`, `ports`, `infra`; an adapter → `domain`,
`ports` and its side's kit (driving also `app`, driven also `infra`); `main` → all; every role →
`kernel`. A crate may also use another crate of its own role, so a feature's `domain` uses the
shared `domain` and another feature's, and a feature's `app` the shared `app`. Adapters are
leaves: nothing but `main` depends on an adapter, and no `domain`, `ports` or `app` crate on a
kit. `hex-lint --capabilities` is authoritative; dev-dependencies are exempt.

### Acceptance

- `arch-jxh.1` `hex-lint` rejects an edge the matrix forbids, all features on (graph, `just check`).

## `arch-yr1` Bounded contexts shall not depend on each other directly

Contexts meet through `kernel` types or wire events, never a call.

### Acceptance

- `arch-yr1.1` The `hex-lint` context axis rejects a cross-context edge (graph, `just check`).

## `arch-izj` A workspace shall cut its core by feature and its edges by technology

A feature is added, changed and deleted on its own, so it is one directory; the edges of every
feature share their technology's machinery, so that machinery is one crate per technology.

`crates/` holds the shared machinery, one crate each: `domain` (`Lifecycle`, `Command`,
`Consumer`, `Step`, `Claim`, `Id`, `Moment`), `ports` (the store and gateway ports), `app` (the application: commit, retry,
idempotency, relay), a kit per edge technology (`http-kit`: the router, the one error mapping,
`Idempotency-Key`; a store kit: the connection, the transaction, the generic store) and
`server`, whose `main()` wires every feature into generics by hand: no DI container, no
registry.

`features/<f>/` holds one crate per role the feature uses, in a directory named for the role or
the technology, with the package named `<f>-<directory>`: `domain`, `ports`, `app`, `http`, a
store. A record has no `app` crate and a lifecycle no store crate (`arch-3q8`). Deleting `features/<f>/` and its
lines in `main()` deletes the feature. `infra` when two driven kits share glue, `wire` on a consumer
outside the process. No `utils` or `common`.

### Acceptance

- `arch-izj.1` A scan in `just check` fails on a member of `features/<f>/` whose package is not `<f>-<directory>`, on a `domain`, `ports` or `app` directory tagged with any role but `domain`, `port-and-adapter` or `usecase`, on any other directory there tagged with a role that is not an adapter, and on a member named `utils` or `common` (lint).

## `arch-u8nl` A feature shall be built from the named primitives only
verification: exempt
verification-reason: review only; no gate is built

Record, Lifecycle (`impl Lifecycle`), Command (`impl Command`), Query (a port method returning a
view), Consumer (`impl Consumer`: an event to a command on another stream, or a derived
row), Port and adapter. The machinery that runs them is fixed. Anything else (a
service object holding state, a helper that writes) is reshaped into one of these: with a
closed set, review is recognising a form.

## `arch-zhm` The core shall do no I/O and run no async code

Every `domain` crate: no `async`, clock, randomness, `std::{env,fs,net,process}`, `println!` or
`tracing`; `serde` and other `domain` crates are its only dependencies. Time, ids and random values arrive as command fields, read once
by the driving adapter, so a decision replays from its inputs.

### Acceptance

- `arch-zhm.1` `effect-audit` flags a dependency that is neither in `pure-deps = ["serde"]` nor a `domain` crate the same run audits (graph, `just check`).
- `arch-zhm.2` The `effect-audit` scan flags a banned call; `// fc-allow: <reason>` is the only escape (lint, `just check`).
- `arch-zhm.3` `effect-audit --strict` flags `async` in the core (lint, `just check`).

## `arch-5mh` A decision shall be a pure function from state and command to a step or a refusal

A lifecycle has a stored name, unique in the service. A step holds events (facts), requests
(effects for a gateway) and claims (unique values, `arch-dohm`). A refusal is a named variant per reason
in the domain's language; I/O failures and malformed input never reach it. An event names one
fact and carries what it decided, never the state after it.

### Acceptance

- `arch-5mh.1` A command returning anything but its lifecycle's step is a compile error (E0308).

## `arch-bim` The evolve function shall be total
verification: exempt
verification-reason: enforced by `arch-j0k.1`

An arm for every pair; an event that does not apply returns the state unchanged. Every (state,
command) pair has a row in the spec's transition table: a new state or a named refusal.

## `arch-dohm` A value that must be unique shall be claimed in the write that takes it

A unique value is a claim in the step, or a record created under that key. The store enforces
it in the same atomic write (a unique index, a conditional put) and a held value comes back as
the lifecycle's named refusal. A query before the write is a check and a write in two steps:
the second caller passes the check before the first writes.

### Acceptance

- `arch-dohm.1` `decide` receives only its own state, so no read can reach a decision (compile).

## `arch-fdo` Illegal states shall be unrepresentable, and types shall stay few

Parse at the edge (`TryFrom` from the DTO; private fields behind a constructor). Either-or is an
`enum`; correlated `Option`s or flags are a defect. Shared fields live once beside the state
`enum`; independent dimensions stay separate fields. A new type per stage only when two fields
differ or a function must be uncallable there; typestate never on stored types. One `Id<S>`
phantom-typed id, not a struct per entity. Money is integer minor units plus currency.

### Acceptance

- `arch-fdo.1` An id of one lifecycle handed to another's command is a compile error (E0271).

## `arch-f5d` State that survives a crash or is observable shall be a record or a lifecycle

Not a flag beside data, an `Arc<Mutex<Status>>`, or two durable writes in one `async fn` (that
is a Tier 2 process). A per-request retry counter is not state. Forgettable state with
unbounded keys (sessions, rate-limit windows) lives in a store of its own with expiry, owned by
its adapter, never in process memory.

### Acceptance

- `arch-f5d.1` `effect-audit` flags a `static` or interior mutability in a domain crate (graph).

## `arch-j0k` Every match inside the workspace shall be exhaustive

No wildcard arm on a state, event, refusal or error; no `#[non_exhaustive]` on internal enums.

### Acceptance

- `arch-j0k.1` The workspace denies `clippy::wildcard_enum_match_arm` (lint, `just check`).

## `arch-btw1` Every stored type shall keep its stored encoding

Records, states, events and requests are stored through their serde derive, or through columns
an adapter round-trips. An encoding only grows: a new variant, a new defaulted field; a changed
meaning is a new variant. A refined type's stored rule is never tightened below what it once
accepted, and loading never calls its constructor.

### Acceptance

- `arch-btw1.1` A constant assertion keeps a refined type's rule for new input no looser than its stored rule (compile, E0080).
