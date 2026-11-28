default: check

[doc("Everything that must be green before a commit. Seconds, not minutes.")]
check: fmt clippy test roles purity ids

[doc("Serve the tasks and the payments. TASKS_DATABASE, TASKS_LISTEN, TASKS_DURABILITY (full|normal) and TASKS_RELAY_ATTEMPTS override the defaults.")]
run:
    cargo run -p server

[doc("Formatting is checked, never applied, so a red is a diff you can read.")]
fmt:
    @cargo fmt --check || (echo 'fmt: run `cargo fmt` and commit the result' && false)

[doc("Lints in Cargo.toml [workspace.lints]: exhaustive matches, no unwrap, must-use outcomes.")]
clippy:
    cargo clippy -q --all-targets -- -D warnings

test:
    cargo test -q

[doc("arch-jxh, arch-yr1: every dependency edge fits the role matrix and stays in its context.")]
roles:
    hex-lint

[doc("The Postgres adapter against a server: lints, concurrent writers and the runtime. Not in `check`: it needs STORE_POSTGRES_URL.")]
postgres:
    @test -n "${STORE_POSTGRES_URL:-}" || (echo 'postgres: set STORE_POSTGRES_URL to a database these tests may write to, or run `just postgres-local`' && false)
    cargo clippy -q -p adapter-postgres --all-targets --features server -- -D warnings
    cargo test -q -p adapter-postgres --features server

[doc("Start a throwaway Postgres under target/, run `just postgres` against it, stop it.")]
postgres-local:
    #!/usr/bin/env bash
    set -euo pipefail
    data=target/postgres
    test -d "$data" || initdb -D "$data" -A trust -U store >/dev/null
    pg_ctl -D "$data" -o "-c listen_addresses=127.0.0.1 -c port=54330 -c unix_socket_directories=''" -l "$data/server.log" -w start >/dev/null
    trap 'pg_ctl -D "$data" -m fast stop >/dev/null' EXIT
    createdb -h 127.0.0.1 -p 54330 -U store store 2>/dev/null || true
    STORE_POSTGRES_URL="host=127.0.0.1 port=54330 user=store dbname=store" just postgres

[doc("arch-zhm: the core does no I/O, reads no clock, runs no async.")]
purity:
    effect-audit --require-domain --strict .

[doc("arch-0id: the requirement ids and their projection are current.")]
ids:
    req check --out requirements.toon

[doc("Continuous integration only: native mutation of the core.")]
mutants-core:
    cargo mutants -p domain --no-shuffle
