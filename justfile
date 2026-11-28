default: check

[doc("Everything that must be green before a commit. Seconds, not minutes.")]
check: fmt clippy roles purity ids

[doc("Serve the skeleton on 127.0.0.1:3000, storing in service.db.")]
run:
    cargo run -p server

[doc("Formatting is checked, never applied, so a red is a diff you can read.")]
fmt:
    @cargo fmt --check || (echo 'fmt: run `cargo fmt` and commit the result' && false)

[doc("Lints in Cargo.toml [workspace.lints]: exhaustive matches, no unwrap, must-use outcomes.")]
clippy:
    cargo clippy -q --all-targets -- -D warnings

[doc("arch-jxh, arch-yr1: every dependency edge fits the role matrix and stays in its context.")]
roles:
    hex-lint

[doc("arch-zhm: the core does no I/O, reads no clock, runs no async.")]
purity:
    effect-audit --require-domain --strict .

[doc("arch-0id: the requirement ids and their projection are current.")]
ids:
    req check --out requirements.toon
