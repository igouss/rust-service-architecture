---
prefix: arch
---

# Edges: ports, stores, effects and adapters

Ports are traits in the shared `ports` and each feature's `ports`; adapters implement them; the
shared `app` holds the machinery that runs lifecycles. A driving adapter holds a feature's use
case, or at Tier 0 the feature's port, never the store. The port says what must hold; how a store achieves it is the adapter's.

## `arch-0yc` A command shall change one stream in one atomic write

The machinery loads the state and its version, calls `decide`, folds the events through
`evolve`, and commits the new state with its events, requests and claims, conditional on the
version it loaded. Nothing else writes a lifecycle. There is no `save(state)` beside it: a
second method makes "call both" a sentence, and sentences are what get violated. A store that
cannot write a stream with its outbox entries atomically is not a system of record for Tier 1
and 2; it may hold derived data.

### Acceptance

- `arch-0yc.1` Only the application reaches the store: driving adapters and `main()` hold use cases over the application, whose store is private (compile).

## `arch-6phf` A version conflict shall be retried inside the machinery and never reach the domain
verification: exempt
verification-reason: no check is kept in the reference implementation

The commit succeeds only if the stored version is the one loaded (compare-and-set). On a
conflict the machinery loads and decides again, which is safe because `decide` is pure, up to a
bound, then answers that the stream is contended. An adapter may serialise writers with a lock
instead (SQLite's single writer, a row lock); the contract is the same.

## `arch-3q8` Records and reads shall go through methods named for the use case
verification: exempt
verification-reason: review only; no gate is built

Methods are named for the use case: `create_customer`, `rename_customer`, `customers_by_region`;
no `Repository<T>`. At Tier 0 they are the feature's port, held by its driving adapter, with no
`app` crate; from Tier 1 a feature's `app` holds its use-case type over the application (a crate
adds methods only to its own types). A create under
a caller-chosen id is conditional on absence; a change carries the version the caller read and
fails as a conflict otherwise (`If-Match`, 412). A query returns a view type from the feature's `ports`, read
straight from the store in its own language (SQL, a key lookup), never through `decide`.

## `arch-w0v` Effects shall leave through the outbox and be performed by the relay

Requests and events are written to the outbox in the commit; requests go to gateways and events
to consumers, both registered in `main()`. External calls happen only there, never between load and
commit. Another stream changes only through a consumer that submits a command to it, so every
unit of work touches one stream. Delivery is at least once, and per-stream order is not preserved:
an entry waiting out a retry is passed by the entries after it. A deferred request in a step is
performed no earlier than its `Moment`, so a lifecycle asks to be told later; the command a reply
becomes carries when it arrived (`Arrived`, `Undelivered`), from the clock `main()` gives the relay.

## `arch-fif` Every consumer shall be idempotent on the entry's id

A consumer is a pure function in `domain` from an event to a target and a command; the
machinery submits it under a key naming the entry and the consumer (`arch-59ap`), so its effect
on the target stream happens once.

### Acceptance

- `arch-fif.1` A `consume` returning anything but a target and a command is a compile error (E0053), and a `domain` crate cannot name `handle` (E0432).

## `arch-1do9` A claimed outbox entry shall be handed to no other claim until its lease ends
verification: exempt
verification-reason: no check is kept in the reference implementation

A claim leases the entry in the same write that hands it out; a relay that dies leaves it to be
claimed after the lease. Each claim counts an attempt, so an entry that kills its relay parks at
the bound. A lease is not a lock: a slow consumer can run twice, which
`arch-fif` allows for. Entries are claimed and marked done, never read by a cursor over ids: ids
commit out of order, so a cursor skips an entry that commits late. Done entries are kept for a
retention the composition root sets. A batch's size times the gateway's timeout stays under the
lease, so no entry is claimed again while its batch runs.

## `arch-22kr` A request shall end: answered by a reply, or parked with its lifecycle told

A gateway's reply comes back as a command on the issuing stream. `Unavailable`
is retried with doubling waits up to a bound the composition root sets; `Rejected`, or the
bound reached, parks the entry with its cause and submits the command that tells the
lifecycle the request went undelivered, so no process waits forever. A command that a reply or
a consumer submits and its stream refuses parks the entry with the refusal as its cause.

## `arch-06ys` Derived data shall be a consumer's pure fold, rebuildable by a command
verification: exempt
verification-reason: review only; purity is `arch-zhm`

A read table, search index or warehouse row is a pure function in `domain` of the source
state. A consumer recomputes it when an event says the source changed; a rebuild applies the
same function to every stored state. It is never patched by hand: a new shape is a new name,
filled by a rebuild, and the old one dropped.

## `arch-59ap` Every mutating request shall be safe to repeat under a key the caller chooses
verification: exempt
verification-reason: no check is kept in the reference implementation

A create uses the `Idempotency-Key` as the new id and is conditional on absence. A command on an
existing stream claims the key in its commit with its answer; a repeat returns the stored
answer and changes nothing. A request without a key is not safe to repeat, and says so.

## `arch-1q6` Errors shall be concrete enums, one per layer, mapped to a status in one place
verification: exempt
verification-reason: review only; no gate is built

| Error | Status |
|---|---|
| invalid input, every failing field at once | 422 |
| a refusal | 409 |
| absent / stale version / contended or unavailable store | 404 / 412 / 503 |
| a stored value that fails to load or encode | 500, logged as a defect |

No `String` errors, no downcasting, no `anyhow` below `main`. The status
mapping lives in one place, `http-kit`, matched without a wildcard.

## `arch-68v` Driving adapters shall be thin
verification: exempt
verification-reason: review only; no gate is built

Parse, refine into a command or record (all field errors at once), call, map the answer. An
`if` about business state in a handler is a ring violation. DTOs live only in adapters.

## `arch-2auf` Async work shall be owned, cancellable, bounded and off the blocking path
verification: exempt
verification-reason: review only; no gate is built

Store and gateway ports are native `async fn` in traits; `domain` is sync. No bare
`tokio::spawn`: `main()` owns tasks in a `JoinSet` with a `CancellationToken`, stops serving when
any task ends, and joins them on shutdown. Any `.await` may be the last line that runs, so what must complete is in a commit or
the outbox. Channels are bounded. Blocking calls (SQLite, CPU work) run in `spawn_blocking`
inside the adapter. Timeouts and rate limits are `tower` layers in adapters. Every
external input is bounded: body size, page size, batch size.

## `arch-0bd` Tracing shall live outside the core
verification: exempt
verification-reason: review only; purity is `arch-zhm`

One span per request and per consumer step, with the stream id, the command and the outcome.
Because `decide` is pure, log `(state, command) → outcome` around it and replay a failure from
its inputs. Redact secrets through `Debug`.

## `arch-blp` Wire events shall be a separate, versioned published language
verification: exempt
verification-reason: review only; no gate is built

Only once a consumer outside the process exists. `wire` depends on nothing internal; the
internal-to-wire mapping is total; a schema change adds a version and old versions stay
readable. Consumed enums are tolerant readers (`#[non_exhaustive]` with a `#[serde(other)]`
variant, the one place it is right).

## `arch-v16v` A warehouse shall keep raw data and recompute partitions deterministically
verification: exempt
verification-reason: review only; no gate is built

Only if one exists. Raw data lands unmodified, partitioned by ingestion date. A batch overwrites
whole partitions: no in-place update, delete or append. A logic change is effective-dated in
code, so an old partition recomputes to its old result.
