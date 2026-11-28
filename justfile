default: check

[doc("Everything that must be green before a commit.")]
check: ids

[doc("arch-0id: the requirement ids and their projection are current.")]
ids:
    req check --out requirements.toon
