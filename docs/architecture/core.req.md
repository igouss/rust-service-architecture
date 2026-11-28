---
prefix: arch
---

# Core: tiers, crates and the domain

For Rust business services: one deployable over whatever store fits the data (SQLite,
Postgres, a document or key-value store; a warehouse or search index for derived data). Three
principles: decisions are pure functions and effects happen at the edge; complexity is spent
only where business rules live, so CRUD stays plain; a rule is enforced by the compiler first,
a gate second, review last. Precedence: gate output, then these documents, then judgement.

## `arch-z6nk` Each feature shall declare its tier, start at the lowest that fits, and be promoted only by its own commit

| Tier | Use when | Shape |
|---|---|---|
| 0 Record | only field validation and uniqueness apply | a refined record; port methods named for the use case |
| 1 Lifecycle | transitions, approvals, rules relating fields over time | a state `enum`, pure `decide` and `evolve`, `app::handle` |
| 2 Process | spans streams, external systems or time | a lifecycle fed by consumers of events and gateway replies |

A spec without a tier is a question, never an assumption upward. Promotion is a refactor commit
with no behaviour change, before the feature commit. Most CRUD features stay at Tier 0.

### Acceptance

- `arch-z6nk.1` Review checks the spec's tier against the code's shape (review, gap ledger).

## `arch-eeyh` The stored state shall be the truth, and event sourcing shall need an ADR

The next decision loads the stored state. Events go to the outbox to reach consumers, not to
rebuild state. Audit history is not a reason for event sourcing; event sourcing, split
read and write stores and a workflow engine each need an ADR ([process](process.req.md)).

### Acceptance

- `arch-eeyh.1` Review rejects state rebuilt from events without an ADR (review).

## `arch-4xd` Each crate shall declare one role and one bounded context

`[package.metadata.hex-arch]` `role` and `context`, in `hex-lint`'s vocabulary (`domain`,
`port-and-adapter`, `usecase`, `driving-adapter`, `driven-adapter`, `kernel`, `infra`,
`composition-root`). `kernel` and `infra` are context `"shared"`.

### Acceptance

- `arch-4xd.1` `hex-lint` aborts on a missing or unknown role (graph, `just check`).

## `arch-jxh` Every dependency edge shall conform to the role matrix

Inward only: `ports` → `domain`; `app` → `domain`, `ports`; adapters → `domain`, `ports` (driving
also `app`, driven also `infra`); `main` → all. Adapters are leaves. `hex-lint --capabilities`
is authoritative; dev-dependencies are exempt.

### Acceptance

- `arch-jxh.1` Cargo rejects an undeclared dependency (compile).
- `arch-jxh.2` `hex-lint` rejects an edge the matrix forbids, all features on (graph, `just check`).

## `arch-yr1` Bounded contexts shall not depend on each other directly

Contexts meet through `kernel` types or wire events, never a call.

### Acceptance

- `arch-yr1.1` The `hex-lint` context axis rejects a cross-context edge (graph, `just check`).

## `arch-izj` A workspace shall start with six crates and grow only on a trigger

`domain`, `ports`, `app`, one store adapter, `adapter-http`, `server`, whose `main()` wires
adapters into generics by hand: no DI container, no registry. Features are modules, never
crates. `kernel` on a second context, `infra` when two adapters share glue, `wire` on a consumer
outside the process. No `utils` or `common`.

### Acceptance

- `arch-izj.2` Review checks each added crate names its trigger (review).

## `arch-u8nl` A feature shall be built from the named primitives only

Record, Lifecycle (`impl Lifecycle`), Command (`impl Command`), Query (a port method returning a
view), Consumer (handles outbox entries: a gateway call, a command on another stream, a derived
row), Port and adapter. `app::handle` and `app::relay` are fixed machinery. Anything else (a
service object holding state, a helper that writes) is reshaped into one of these: with a
closed set, review is recognising a form.

### Acceptance

- `arch-u8nl.1` Review checks each public item of `domain` and `app` is a primitive or a type one names (review, gap ledger).

## `arch-zhm` The core shall do no I/O and run no async code

`domain`: no `async`, clock, randomness, `std::{env,fs,net,process}`, `println!` or `tracing`;
`serde` is its only dependency. Time, ids and random values arrive as command fields, read once
by the driving adapter, so a decision replays from its inputs.

### Acceptance

- `arch-zhm.1` `effect-audit` with `pure-deps = ["serde"]` flags any other dependency (graph, `just check`).
- `arch-zhm.2` The `effect-audit` scan flags a banned call; `// fc-allow: <reason>` is the only escape (lint, `just check`).
- `arch-zhm.3` `effect-audit --strict` flags `async` in the core (lint, `just check`).

## `arch-5mh` A decision shall be a pure function from state and command to a step or a refusal

```rust
pub trait Lifecycle: Sized + Serialize + DeserializeOwned {
    const NAME: &'static str;
    type Event: Serialize + DeserializeOwned;
    type Request: Serialize + DeserializeOwned;
    type Refusal: Serialize;
    fn initial() -> Self;
    fn evolve(self, event: &Self::Event) -> Self;
}
pub struct Step<S: Lifecycle> { pub events: Vec<S::Event>, pub requests: Vec<S::Request>, pub claims: Vec<Claim> }
pub trait Command {
    type Reads: Lifecycle;
    fn decide(self, state: &Self::Reads) -> Result<Step<Self::Reads>, <Self::Reads as Lifecycle>::Refusal>;
}
```

`NAME` is the stored key of the lifecycle, unique in the service. Events are facts, requests are effects for a gateway, claims are unique values (`arch-dohm`).
`Never` fills `Request` or `Refusal` when there are none. A refusal is a named variant per reason
in the domain's language; I/O failures and malformed input never reach it. An event names one
fact and carries what it decided (`Charged { amount }`, never `AccountUpdated { account }`).

### Acceptance

- `arch-5mh.1` A command returning anything but its lifecycle's step is a compile error (E0308).
- `arch-5mh.3` Review checks each event carries what was decided, not the state after it (review, gap ledger).

## `arch-bim` The evolve function shall be total

An arm for every pair; an event that does not apply returns the state unchanged. Every (state,
command) pair has a row in the spec's transition table: a new state or a named refusal.

### Acceptance

- `arch-bim.1` `clippy::wildcard_enum_match_arm` is denied, so every pair is spelled out (lint).

## `arch-dohm` A value that must be unique shall be claimed in the write that takes it

A unique email is a `Claim` in the step, or a record created under that key. The store enforces
it in the same atomic write (a unique index, a conditional put) and a held value comes back as
the lifecycle's named refusal. A query before the write is a check and a write in two steps:
the second caller passes the check before the first writes.

### Acceptance

- `arch-dohm.1` `decide` receives only its own state, so no read can reach a decision (compile).
- `arch-dohm.4` Review checks no query result enters a write as proof a value is free (review, gap ledger).

## `arch-fdo` Illegal states shall be unrepresentable, and types shall stay few

Parse at the edge (`TryFrom` from the DTO; private fields behind a constructor). Either-or is an
`enum`; correlated `Option`s or flags are a defect. Shared fields live once beside the state
`enum`; independent dimensions stay separate fields. A new type per stage only when two fields
differ or a function must be uncallable there; typestate never on stored types. One `Id<S>`
phantom-typed id, not a struct per entity. Money is integer minor units plus currency.

### Acceptance

- `arch-fdo.2` An id of one lifecycle handed to another's command is a compile error (E0271).
- `arch-fdo.3` Review holds the rest (review).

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

- `arch-btw1.1` The stored-encoding test pins the JSON of every variant of every stored type.
- `arch-btw1.2` A new variant does not compile until that test's match names it (compile).
- `arch-btw1.3` A constant assertion keeps a refined type's rule for new input no looser than its stored rule (compile, E0080).
