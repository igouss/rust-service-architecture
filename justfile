default: check

[doc("Everything that must be green before a commit.")]
check: ids

[doc("arch-0id: every requirement id is minted and recorded in .req/ids.")]
ids:
    #!/usr/bin/env bash
    set -euo pipefail
    projection="$(mktemp --suffix .toon)"
    trap 'rm -f "$projection"' EXIT
    req generate --out "$projection" >/dev/null
    req check --out "$projection"
