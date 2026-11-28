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

[doc("arch-zhm: the core does no I/O, reads no clock, runs no async.")]
purity:
    effect-audit --require-domain --strict .

[doc("arch-0id: the requirement ids and their projection are current.")]
ids:
    req check --out requirements.toon

[doc("Continuous integration only: native mutation of the core.")]
mutants-core:
    cargo mutants -p domain --no-shuffle
