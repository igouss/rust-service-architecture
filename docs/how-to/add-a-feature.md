# Add a feature

Run `just check` after each step. Rule ids point into [`docs/architecture/`](../architecture/).
A feature is a directory, `features/<f>/`, holding one crate per role it uses (`arch-izj`);
each crate is named `<f>-<directory>` and tagged with its role.

## 1. Pick the tier

Tier 0 unless the spec names a rule that relates fields over time. Write the tier in the spec;
if it is missing, ask. Promoting an existing feature is its own commit first, with no
behaviour change.

## 2. Tier 0: a record

1. `features/<f>/domain`: the record type with refined fields, built by `TryFrom` from its input.
2. `features/<f>/ports`: methods named for the use case (`create_x`, `rename_x`, `xs_by_y`) and
   the view types they return. A create is conditional on absence; a change carries the version read.
3. `features/<f>/<store>`: implement them natively over the store kit's transaction, with any
   unique index the record needs.
4. `features/<f>/app`: the feature's use-case type over the application, a method for each,
   calling the port (`arch-3q8`).
5. `features/<f>/http`: parse, call the use case, answer through `http-kit`'s error mapping
   (`arch-1q6`). Updates take `If-Match`.
6. `server`: wire the store crate, the use case and the routes in `main()`.

No state `enum`, no events, no `handle`.

## 3. Tier 1: a lifecycle

1. Operator first, in `features/<f>/domain`: the state, event and refusal enums, the command
   structs, the EARS clauses in each command's doc comment, the transition table (`arch-dn0`,
   `arch-0d2`).
2. Bodies: `impl Command`, `evolve`. No store crate: the store kit keeps the lifecycle.
3. A unique value is a `Claim` in the step (`arch-dohm`), never a query first.
4. `features/<f>/http`: the route builds the command (time and ids as fields), calls the use case
   with the caller's `Idempotency-Key` (`arch-59ap`), and answers through `http-kit` (`arch-1q6`).
5. Reads are methods of the feature's use case named for the use case (`arch-3q8`).

## 4. Tier 2: a process

A lifecycle like any other. What changes another stream or calls another system is a request or
an event in the step, handled by an `impl Consumer` in the feature's `domain`, run from its `app` and registered in `main()`
(`arch-w0v`). A gateway's reply is a command back on the issuing stream; a request that will never
be performed arrives as a command saying so (`arch-22kr`). The machinery keys what a consumer
submits by the entry (`arch-fif`). A feature that reads another's events depends on that feature's `domain`.

## Stop and ask

Stop with the rule id instead of working around it: the operator's decisions are `arch-0bz`,
stored encodings `arch-btw1`, escapes `arch-tsu`, and ports, domain types and dependencies the
"Early feedback" rules in [`AGENTS.md`](../../AGENTS.md#early-feedback), with what they exempt.
