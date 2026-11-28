# Add a feature

Run `just check` after each step. Rule ids point into [`docs/architecture/`](../architecture/).

## 1. Pick the tier

Tier 0 unless the spec names a rule that relates fields over time. Write the tier in the spec;
if it is missing, ask. Promoting an existing feature is its own commit first, with no
behaviour change.

## 2. Tier 0: a record

1. In `domain`: the record type with refined fields, built by `TryFrom` from its input.
2. In `ports`: methods named for the use case (`create_x`, `rename_x`, `xs_by_y`) and the view
   types they return. A create is conditional on absence; a change carries the version read.
3. In the store adapter: implement them natively, with any unique index the record needs, and
   add the clauses to the conformance suite.
4. In `app`: a method of the application for each, calling the port.
5. In `adapter-http`: parse, call the application, map the answer. Updates take `If-Match`.

No state `enum`, no events, no `handle`.

## 3. Tier 1: a lifecycle

1. Operator first: the state, event and refusal enums, the command structs, the EARS clauses
   in each command's doc comment, the transition table (`arch-dn0`, `arch-0d2`).
2. Bodies: `impl Command`, `evolve`. One test per clause, calling `decide` directly; every
   cell of the table covered. Pin each new variant's stored encoding (`arch-btw1`).
3. A unique value is a `Claim` in the step (`arch-dohm`), never a query first.
4. The route builds the command (time and ids as fields), calls the application with the caller's
   `Idempotency-Key` (`arch-59ap`), and maps the answer through the one error mapping (`arch-1q6`).
5. Reads are methods of the application named for the use case (`arch-3q8`).

## 4. Tier 2: a process

A lifecycle like any other. What changes another stream or calls another system is a request or
an event in the step, handled by a consumer registered in `main()` (`arch-w0v`). A gateway's
reply is a command back on the issuing stream; a request that will never be performed arrives
as a command saying so (`arch-22kr`). Consumers
are idempotent on the entry id (`arch-fif`).

## Stop and ask

Stop with the rule id instead of working around it when the change needs a new crate, a
dependency in `domain` or `ports`, a change to an existing port signature or stored variant, an
`allow`, a lint change, or anything `arch-0bz` lists. A new variant, command, record
or lifecycle for the feature you were asked for is the expected path.
