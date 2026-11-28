# Add a use case

A use case is a command on a lifecycle, plus whatever reads the facts it produces. Below,
`<lifecycle>` names the lifecycle's module in the core and `<area>` the shell module that holds
its policies and queries. Run `just check` after each step; it takes seconds.

## 1. Write the contract first, in EARS

One clause per behaviour, in the doc comment of the command, before any body:

- "While the <lifecycle> is `<State>`, when `<Command>` is decided, `decide` shall emit `<Fact>`."
- "If the <lifecycle> is `<OtherState>`, then `decide` shall refuse with `<Refusal>`."

Each clause becomes one test, named after it. That is the test budget: a test per clause, not
a search for more cases. Move on when `just check` is green.

## 2. Core: the `<lifecycle>` module of the domain crate

A new command on an existing lifecycle:

1. Add the command `struct` and `impl Command` for it. `decide` returns `Ok(vec![facts])` or
   `Err(refusal)`.
2. If it produces a new fact, add the variant to the lifecycle's event `enum`; the compiler
   then lists every `match` that must handle it (`evolve`, each projection, the policy).
3. If it can refuse for a new reason, add the variant to the lifecycle's refusal `enum`.
4. Add one entity test per EARS clause in the module's `tests` module: fold the given facts
   into a state, call `decide`, compare.
5. Add the new variants to the stored-encoding test: each one's JSON in its type's match, and a
   pinned sample.

A new event or refusal variant is not contained in the domain crate: the compiler names every
exhaustive `match` on it, in the shell (the policy) and in the driving adapter (the refusal's
name and status). Fix those in the same commit, so the commit builds.

A new lifecycle is the same in a new module: state `enum`, event `enum`, refusal `enum` (or
`Never`), `impl Lifecycle` with a `NAME` no other lifecycle uses (`just check` names a
duplicate), then `pub mod` it in the domain crate's root.

Time, ids and random values are fields of the command; the adapter supplies them
([`arch-fh9`](../architecture/core.req.md)).

## 3. Shell: the `<area>` module of the app crate

The app crate's root is the fixed machinery (`app::handle`, `app::react`, `app::resume`,
`app::project`); do not add to it. Policies and queries go in a module per area.

1. A new lifecycle needs `impl Policy for <Lifecycle>`; without it `app::handle` does not
   compile for its commands. An empty policy matches every event and returns `Ok(())`.
2. To keep a derived view, write an `impl Projection` in the lifecycle's module and call
   `app::project(unit, fact)` from the policy. `apply` sees only the row and the fact, so a
   fact must carry whatever its views need to fold it; decide that before the fact's encoding is
   first stored.
3. To start or advance a process manager, call `app::react(unit, &id, <Progress>)` from the
   policy arm of the fact that causes it. What its gateway answers to a request is a `Reply`
   type in the lifecycle's module with `impl From<<Reply>> for <Progress>`; a request that will
   never be performed arrives as `impl From<Undelivered<<Request>>> for <Progress>`. The relay
   applies both.
4. A query is a function over `journal.read(|view| …)`, reading state rows or a view's rows.
5. Add use-case tests through `app::handle` against an in-memory store: the answer, the stored
   state, each view, the outbox, the rejections.

Nothing in the ports crate or a store adapter changes for a new use case.

## 4. Driving adapter

1. Add the route. Its handler parses the path and body into the command, refusing malformed
   input with 400 before a command exists, then calls `app::handle` off the async executor.
   A creating route takes the new stream's id from the caller's `Idempotency-Key`, so a
   repeated request cannot create a second one.
2. Map the `Answer` exhaustively: accepted is 204, a refusal is 409 with its name. Record the
   route, the command and the outcome on the request span; never log user text.
3. A route does not render what the page shows. Where the adapter pushes a view after every
   commit, a new thing to show goes in the query that push reads and in the function that
   renders it. Escape user text.
4. Add route tests, one file per area, one behaviour per test: each status, the rendered
   markup, and that a commit produces a new push.

## 5. Before you call it done

- `just check` is green.
- `just views` if you added a lifecycle or changed `evolve`; commit the regenerated files.
- A lint you are tempted to silence is fixed instead: `just check` rejects an `allow`
  attribute outside test code.

## When to stop and ask

Stop and report, with the rule id, instead of working around it when the change needs any of:
a new method on a port, a new crate, a dependency in the domain or ports crate (one inside an
adapter, the composition root or a test is yours to choose and to name in the commit), a second
way to write (`arch-s6q`), a comment, an `allow` attribute, a change to the lints or to a
`pure-deps` list, removing or renaming an existing variant of a stored type (`arch-btw1`), or
weakening a test (`arch-tsu` says exactly what counts as weakening and what does not;
`arch-0bz`).

Adding a variant, a command or a lifecycle for the feature you were asked for is the expected
path, not a reason to stop.
