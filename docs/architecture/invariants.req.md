---
prefix: arch
---

# Invariants

Every service built on this architecture holds these. Each acceptance criterion names the
check that decides it. `just mutants` plants every listed mutant and exits non-zero unless each dies as stated.

## `arch-30c` The system shall apply exactly one outcome per handled command

When a command is handled, the system shall apply exactly one outcome through `Unit::apply`:
an accepted transition, holding the new state with the facts and requests that produced it, or
a refusal.

Participants: `ports::decide`, `ports::react`, `Unit::apply`, `app::handle`.

### Acceptance

- `arch-30c.1` Applying anything but an `Outcome` is a compile error (E0308).
- `arch-30c.2` Building a `Transition` outside `ports` is a compile error: its fields are private (E0451) and its only constructor is the private fold (E0624).
- `arch-30c.4` An `Outcome` that is computed and never applied is a compile error under `unused_must_use = "deny"`.

## `arch-jwo4` The system shall store, for each lifecycle, the fold of its facts

When an accepted transition is applied, the system shall store as the lifecycle's state the
fold of the transition's facts over the state the decision read, and shall append those facts.
The state row is the stored truth that the next decision loads; the facts are its history.

Participants: `ports::Transition`, `Unit::apply`, the store adapter.

### Acceptance

- `arch-jwo4.1` The stored state is the fold of the facts through `Lifecycle::evolve`: a use-case test fails when the fold skips `evolve` and when the state row is not written.
- `arch-jwo4.2` Each fact takes the next version of its stream and its own position in the log: a store-adapter test.
- `arch-jwo4.3` A reopened database file loads the same state and version: a store-adapter test.

## `arch-qve` The system shall record every refusal

If `decide` refuses a command, then the system shall record the refusal and change neither the
state nor its version.

Participants: `Command::decide`, `Lifecycle::Refusal`, `Unit::apply`.

### Acceptance

- `arch-qve.2` A refusal is answered, recorded, and changes nothing else: a use-case test.

## `arch-0yc` The system shall write everything a command causes in one transaction

When a command is handled, the system shall write the state, its facts, its refusal, every
read-model row its policies fold, every process-manager step they trigger and every request
those steps issue in one transaction, or none of them.

Participants: `Journal::write`, `Unit::apply`, `Policy::after`, the store adapter.

### Acceptance

- `arch-0yc.1` No write is reachable outside a unit of work: `Journal::write` is the only way to obtain a `Unit`: a compile error.
- `arch-0yc.2` A unit that fails after applying stores nothing: a store-adapter test.
- `arch-0yc.3` A process-manager step and its request are stored with the fact that triggered them: a use-case test.

## `arch-goru` A unit of work shall apply a bounded number of outcomes

While a unit of work has applied fewer than `Unit::VISITS` outcomes to a stream and fewer than
`Unit::OUTCOMES` in all, the system shall apply the next. If a unit of work has applied
`Unit::VISITS` outcomes to the stream the next is for, or `Unit::OUTCOMES` in all, then the
system shall refuse the next with `StoreError::Runaway`, naming the lifecycle it was for and
the count it reached, and the unit shall store nothing.

Participants: `Unit::apply`, `Policy::after`, `app::react`.

### Acceptance

- `arch-goru.1` Two policies that trigger each other end as a named error with nothing stored: a use-case test.
- `arch-goru.2` A cascade of exactly the bound is stored and one outcome more is refused: a use-case test.
- `arch-goru.3` One fact whose policy reaches more streams than a stream may be visited is stored: a use-case test.
- `arch-goru.4` A cascade that never returns to a stream is stored up to the bound on all outcomes and refused one past it: a use-case test.

## `arch-9k6q` The system shall hand every fact to its lifecycle's policy before the unit ends

When a fact is recorded, the system shall pass it to its lifecycle's policy inside the same
unit of work.

Participants: `ports::Applied`, `ports::Finished`, `app::handle`, `app::react`, `app::resume`, `Policy::after`.

### Acceptance

- `arch-9k6q.1` Applied facts that never reach a policy are a compile error: `Applied` is `must_use`.
- `arch-9k6q.2` A lifecycle without a policy cannot be handled (E0277).
- `arch-9k6q.3` Facts that skip the policy fail a use-case test.

## `arch-fif` The system shall perform every request at least once

When a request is in the outbox, the system shall perform it at least once, shall finish it
only in the unit of work that applies its gateway's reply, and its receiver shall drop a second
copy by its `RequestId`.

Participants: `Outbox`, `app::relay`, every `Gateway`.

### Acceptance

- `arch-fif.1` A performed request is marked done and not performed again: a use-case test.
- `arch-fif.2` A request whose gateway fails stays claimable and does not hold back the next one: a use-case test.
- `arch-fif.3` Each real gateway performs one request twice and has one effect: a gateway test (CI).

## `arch-1do9` A claimed request shall be handed to no other claim until its lease ends

When a request is claimed, the system shall put it off until the moment the claim names, in
the transaction that hands it out. While that moment has not come and the request has not
failed, the system shall hand it to no other claim. When the moment comes and the request is
still open, the system shall hand it out again.

Participants: `Outbox::claim`, `Store::requests`, `app::Retry`, `app::relay`.

### Acceptance

- `arch-1do9.1` A request under a lease is not claimed again before the lease ends and is claimed again when it does, one request or many: a store-adapter test.
- `arch-1do9.2` A failure inside the lease decides when the request is due, and a claim with no lease moves nothing: a store-adapter test.
- `arch-1do9.3` While the relay performs a request no other claim is handed it, and a relay that died leaves it until the lease ends: a use-case test.
- `arch-1do9.4` Postgres relays claiming at once are each handed different requests: `just postgres`.

## `arch-ruz9` A gateway's reply shall re-enter the lifecycle that issued the request, once

When a gateway has performed a request, the system shall turn its reply into a reaction,
apply that reaction to the lifecycle and stream that issued the request, and finish the
request, in one unit of work. If the request is already finished, then the system shall apply
nothing.

Participants: `Gateway::Reply`, `app::relay`, `app::resume`, `Unit::finish`, `Writer::finish`.

### Acceptance

- `arch-ruz9.1` A reply advances the process manager with no call from outside the relay: a use-case test.
- `arch-ruz9.2` A request finished twice applies its reaction once, in two units or in one: a store-adapter test.
- `arch-ruz9.3` The reaction is applied to the stream that issued the request, and only as its lifecycle: a store-adapter test.
- `arch-ruz9.4` A unit that fails after finishing a request leaves it claimable: a store-adapter test.
- `arch-ruz9.5` The facts of a finished request that never reach a policy are a compile error: `Finished` is `must_use`.

## `arch-22kr` A request shall end: finished by a reply, or parked with its lifecycle told

If a gateway rejects a request, or has been unavailable for it as often as the relay's bound
allows, then the system shall park the request, record the cause, and apply to the lifecycle
that issued it the reaction built from `Undelivered`, in one unit of work. While a request has
failed less often than the bound and was not rejected, the system shall offer it again, and
not before the wait that its count of failures gives has passed since the failure.

If the unit that applies a reply fails and the store is neither unavailable nor misconfigured,
then the system shall count a failed attempt, and shall go on to the next request. If that
unit has failed as often as the bound allows, or the unit that parks a request fails so, then
the system shall park the request with the error as its cause and apply no reaction.

Participants: `GatewayError`, `domain::Undelivered`, `app::relay`, `app::abandon`, `Unit::park`, `Unit::strand`, `Writer::park`.

### Acceptance

- `arch-22kr.1` An unavailable request is offered again with its failure counted: a use-case test.
- `arch-22kr.2` A rejected request is not offered again and its lifecycle is told: a use-case test.
- `arch-22kr.3` A request that fails as often as the bound is parked and its lifecycle is told: a use-case test.
- `arch-22kr.4` A parked request is closed once, like a finished one: a store-adapter test.
- `arch-22kr.5` A parked request can be read where the store keeps it, with its cause and its attempts: a store-adapter test of each store, read with SQL where the store is SQL.
- `arch-22kr.6` A reply whose unit fails is counted, does not hold back the next request, and at the bound is parked with nothing applied: a use-case test.
- `arch-22kr.7` A failed request is put off for a wait that doubles with each failure up to a longest wait, and no store hands it out before that moment: a use-case test for the wait and a store-adapter test for the claim.
- `arch-22kr.8` A request whose lifecycle cannot be told is parked all the same, with a cause: a use-case test and a store-adapter test.

## `arch-oif` A read model shall hold exactly the fold of its lifecycle's facts up to its position

When a fact is projected, the system shall write the row and the read model's position
together, the row shall be the projection's fold of the previous row and that fact, and the
system shall refuse a fact at or below the position.

Participants: `Projection`, `ports::project`, `Unit::put`, `app::project`, `app::rebuild`.

### Acceptance

- `arch-oif.1` Building a `Change` outside `ports` is a compile error (E0451).
- `arch-oif.2` A `Change` that is computed and never put is a compile error.
- `arch-oif.3` A change at or below the position is refused: a store-adapter test.
- `arch-oif.4` The fold reads the previous row: a use-case test.
- `arch-oif.5` A rebuilt read model equals the live one: a use-case test.

## `arch-a90r` A recorded fact shall be built only by ports, from a write or a read of the store

The system shall build a `Recorded` fact only when `Unit::apply` appends it or `Unit::facts`
reads it back, so nothing outside `ports` can make one up. A fact carried out of a unit that
then fails was appended and rolled back; it is still one `ports` built.

Participants: `ports::Recorded`, `Unit::apply`, `Unit::facts`.

### Acceptance

- `arch-a90r.1` Building a `Recorded` outside `ports` is a compile error: its fields are private (E0451).

## `arch-hbw` Aggregates shall issue no requests

A command's `decide` shall return facts only; requests come from process managers.

Participants: `domain::Command`, `domain::Reaction`.

### Acceptance

- `arch-hbw.1` Returning a request from `Command::decide` is a compile error (E0308).

## `arch-bim` The evolve function shall be total

`Lifecycle::evolve` shall return a state for every pair of state and event.

Participants: every `Lifecycle` implementation.

### Acceptance

- `arch-bim.1` Every `match` on a state type spells out each pair: `clippy::wildcard_enum_match_arm` is denied, and the `wildcards` recipe reads tuple matches.

## `arch-7k8` The internal-to-wire event mapping shall be total and versioned

Once a `wire` crate exists, the system shall map every internal event to a versioned wire
event.

Participants: `wire`, the publishing adapter.

### Acceptance

- `arch-7k8.1` The `From<Event>` impl in `wire` matches every variant with no wildcard arm.

## `arch-9ln` The system shall answer queries without calling decide

When a query is received, the system shall answer it from state rows or a read model without
calling `decide`.

Participants: queries in `app`, `Journal::read`, `View`.

### Acceptance

- `arch-9ln.1` A `View` has no method that writes or decides (T1).
