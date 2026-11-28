---
prefix: arch
---

# Edges: ports, stores, effects and adapters

Ports are traits in `ports`; adapters implement them; `app` holds the two pieces of machinery
that run lifecycles. The port says what must hold; how a store achieves it is the adapter's.

## `arch-0yc` A command shall change one stream in one atomic write

`app::handle` loads the state and its version, calls `decide`, folds the events through
`evolve`, and commits the new state with its events, requests and claims, conditional on the
version it loaded. Nothing else writes a lifecycle. There is no `save(state)` beside it: a
second method makes "call both" a sentence, and sentences are what get violated.

### Acceptance

- `arch-0yc.4` No lifecycle write is reachable except through `app::handle`: the commit's argument type has private fields, built only by the fold (compile, E0451).

## `arch-6phf` A version conflict shall be retried inside the machinery and never reach the domain

The commit succeeds only if the stored version is the one loaded (compare-and-set). On a
conflict `app::handle` loads and decides again, which is safe because `decide` is pure, up to a
bound, then answers `StoreError::Contended`. An adapter may serialise writers with a lock
instead (SQLite's single writer, a row lock); the contract is the same.

### Acceptance

- `arch-6phf.1` The conformance suite runs concurrent commands on one stream against each adapter and finds each applied exactly once (`just check`).

## `arch-1xwe` Each store adapter shall pass the conformance suite of the ports it implements

The suite in `ports` (behind a `test-util` feature) states each port's contract once: atomic
commit, compare-and-set, claims refused when held, outbox entries claimed by one relay at a
time. Every adapter runs it against the real store, and `app` tests run on that store too (SQLite in
memory): no fake to drift from it. A store that cannot meet a clause (no atomic write of a stream with its
outbox entries) is not a system of record for Tier 1 and 2; it may hold derived data. No
mocking library.

### Acceptance

- `arch-1xwe.1` Each store adapter's test target runs the conformance suite (`just check`).

## `arch-3q8` Tier 0 records and all reads shall go through port methods named for the use case

`create_customer`, `rename_customer`, `customers_by_region`; no `Repository<T>`. A create under
a caller-chosen id is conditional on absence; a change carries the version the caller read and
fails as a conflict otherwise (`If-Match`, 412). A query returns a view type from `ports`, read
straight from the store in its own language (SQL, a key lookup), never through `decide`.

### Acceptance

- `arch-3q8.1` The role matrix keeps store adapters out of `domain` and `app` (graph). A store driver as an external dependency of `app` passes it: gap ledger.

## `arch-w0v` Effects shall leave through the outbox and be performed by the relay

Requests and events are written to the outbox in the commit; `app::relay` hands each to its
consumers, registered in `main()`. External calls happen only there, never between load and
commit. Another stream changes only through a consumer that submits a command to it, so every
unit of work touches one stream. Delivery is at least once.

## `arch-fif` Every consumer shall be idempotent on the entry's id

A consumer drops a second delivery by the outbox entry id. A command submitted by a consumer
carries that id as its idempotency key (`arch-59ap`), so its effect on the target stream
happens once.

## `arch-1do9` A claimed outbox entry shall be handed to no other claim until its lease ends

A claim leases the entry in the same write that hands it out; a relay that dies leaves it to be
claimed after the lease. A lease is not a lock: a slow consumer can run twice, which
`arch-fif` allows for. Entries are claimed and marked done, never read by a cursor over ids: ids
commit out of order, so a cursor skips an entry that commits late.

### Acceptance

- `arch-1do9.4` A claimed entry is not handed out again before its lease ends, and is after: the conformance suite (`just check`).

## `arch-22kr` A request shall end: answered by a reply, or parked with its lifecycle told

A gateway's reply comes back as a command on the issuing stream (`From<Reply>`). `Unavailable`
is retried with doubling waits up to a bound the composition root sets; `Rejected`, or the
bound reached, parks the entry with its cause and submits the command built from
`Undelivered<Request>`, so no process waits forever.

## `arch-06ys` Derived data shall be a consumer's pure fold, rebuildable by a tested command

A read table, search index or warehouse row is a pure function in `domain` of the source
state. A consumer recomputes it when an event says the source changed; a rebuild applies the
same function to every stored state. It is never patched by hand: a new shape is a new name,
filled by a rebuild, and the old one dropped.

### Acceptance

- `arch-06ys.1` The purity gates of `arch-zhm` cover the fold (graph, lint).

## `arch-59ap` Every mutating request shall be safe to repeat under a key the caller chooses

A create uses the `Idempotency-Key` as the new id and is conditional on absence. A command on an
existing stream claims the key in its commit with its answer; a repeat returns the stored
answer and changes nothing. A request without a key is not safe to repeat, and says so.

### Acceptance

- `arch-59ap.2` A key that is not a UUID is answered 400 before a command exists: a route test.

## `arch-1q6` Errors shall be concrete enums, one per layer, mapped to a status in one place

| Error | Defined in | Status |
|---|---|---|
| invalid input, every failing field at once | `adapter-http` | 422 |
| a refusal | `domain` | 409 |
| `NotFound` / `Conflict` / `Contended` | `ports` | 404 / 412 / 503 |
| `Unavailable` (pool, timeout) | `ports` | 503 |
| `Corrupt` (stored value failed to load) | `ports` | 500, logged as a defect |

Outside `domain`, `thiserror` enums; refusals derive only `serde`. No `String` errors, no downcasting, no `anyhow` below `main`. The status
mapping lives only in `IntoResponse for ApiError`, matched without a wildcard.

### Acceptance

- `arch-1q6.1` The `pure-deps` allowlist keeps `anyhow` out of the core (graph).

## `arch-68v` Driving adapters shall be thin
verification: exempt
verification-reason: review only; no gate is built

Parse, refine into a command or record (all field errors at once), call, map the answer. An
`if` about business state in a handler is a ring violation. DTOs live only in adapters.

## `arch-2auf` Async work shall be owned, cancellable, bounded and off the blocking path
verification: exempt
verification-reason: review only; no gate is built

Store and gateway ports are native `async fn` in traits; `domain` is sync. No bare
`tokio::spawn`: `main()` owns tasks in a `JoinSet` with a `CancellationToken` and joins them on
shutdown. Any `.await` may be the last line that runs, so what must complete is in a commit or
the outbox. Channels are bounded. Blocking calls (SQLite, CPU work) run in `spawn_blocking`
inside the adapter. Timeouts, retries and rate limits are `tower` layers in adapters. Every
external input is bounded: body size, page size, batch size.

## `arch-0bd` Tracing shall live outside the core

One span per request and per consumer step, with the stream id, the command and the outcome.
Because `decide` is pure, log `(state, command) → outcome` around it and replay a failure in a
test. Redact secrets through `Debug`.

### Acceptance

- `arch-0bd.1` The `pure-deps` allowlist keeps `tracing` out of the core (graph).

## `arch-blp` Wire events shall be a separate, versioned published language

Only once a consumer outside the process exists. `wire` depends on nothing internal; the
internal-to-wire mapping is total; a schema change adds a version and old versions stay
readable. Consumed enums are tolerant readers (`#[non_exhaustive]` with a `#[serde(other)]`
variant, the one place it is right).

### Acceptance

- `arch-blp.2` `tolerant-reader-audit` flags a closed enum over a growable schema enum (CI).

## `arch-v16v` A warehouse shall keep raw data and recompute partitions deterministically
verification: exempt
verification-reason: review only; no gate is built

Only if one exists. Raw data lands unmodified, partitioned by ingestion date. A batch overwrites
whole partitions: no in-place update, delete or append. A logic change is effective-dated in
code, so an old partition recomputes to its old result.
