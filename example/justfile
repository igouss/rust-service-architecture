default: check

[doc("arch-ajd: every gate, in seconds; the pre-commit hook runs it.")]
check: fmt clippy layout roles purity

[doc("Serve the example on 127.0.0.1:3000, storing in service.db.")]
run:
    cargo run -p server

[doc("Formatting is checked, never applied, so a red is a diff you can read.")]
fmt:
    @cargo fmt --check || (echo 'fmt: run `cargo fmt` and commit the result' && false)

[doc("Lints in Cargo.toml [workspace.lints]: exhaustive matches, no unwrap, must-use outcomes.")]
clippy:
    cargo clippy -q --all-targets -- -D warnings

[doc("arch-izj.1: a feature crate is features/<f>/<directory>, named <f>-<directory>, tagged with the role its directory names; no utils or common.")]
layout:
    #!/usr/bin/env bash
    set -euo pipefail
    findings="$(cargo metadata --format-version 1 --no-deps | jq -r --arg root "$PWD/" '
          .packages[]
          | (.manifest_path | ltrimstr($root)) as $path
          | ($path | split("/")) as $parts
          | .name as $name
          | (.metadata["hex-arch"].role // "none") as $role
          | ({"domain": ["domain"], "ports": ["port-and-adapter"], "app": ["usecase"]}[$parts[2] // ""] // ["driving-adapter", "driven-adapter"]) as $roles
          | if ($name == "utils" or $name == "common" or ($parts | index("utils")) != null or ($parts | index("common")) != null) then "\($path): no utils or common crate"
            elif $parts[0] != "features" then empty
            elif ($parts | length) != 4 then "\($path): a feature crate is features/<feature>/<directory>/Cargo.toml"
            elif $name != "\($parts[1])-\($parts[2])" then "\($path): the package is \($name), not \($parts[1])-\($parts[2])"
            elif ($roles | index($role)) == null then "\($path): \($parts[2]) is tagged \($role), not \($roles | join(" or "))"
            else empty end')"
    if [ -n "$findings" ]; then
        echo "$findings"
        exit 1
    fi

[doc("arch-ajd, arch-049: install the pre-commit and commit-msg hooks in this clone.")]
hooks:
    git config core.hooksPath "$(git rev-parse --show-prefix)hooks"

[doc("arch-jxh, arch-yr1: every dependency edge fits the role matrix and stays in its context.")]
roles:
    hex-lint

[doc("arch-zhm: the core does no I/O, reads no clock, runs no async.")]
purity:
    effect-audit --require-domain --strict .
