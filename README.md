# rust-service-architecture

A prescribed architecture for Rust business services. Written to be read and followed by AI
coding agents; if you are one, read [`AGENTS.md`](AGENTS.md) first.

The rules are in [`docs/architecture/`](docs/architecture/): `core`, `edges`, `process`. The
tiers a feature is built at are `arch-z6nk` in [`core.req.md`](docs/architecture/core.req.md).
To add a feature, follow [`docs/how-to/add-a-feature.md`](docs/how-to/add-a-feature.md).

## The repository

| Path | Holds |
|---|---|
| `docs/architecture/*.req.md` | the rules, one `##` requirement each, with minted ids |
| `.req/ids/` | the id registry `req` keeps |
| `docs/how-to/` | procedures that apply the rules |

## Check

```sh
just check        # every requirement id is minted and recorded
```
