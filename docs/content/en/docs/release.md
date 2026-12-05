---
title: "Release"
linkTitle: "Release"
weight: 9
---

## What can be released

Nothing is on crates.io yet. Three packages are meant to be published once the
port is accepted:

| Package | Version | Contents | Publishable today |
|---------|---------|----------|-------------------|
| `gremlin` | 0.1 | GraphSON codec and traversal DSL, no `hg-*` dependency | yes, `cargo publish --dry-run` passes |
| `difft` | 0.1 | record-and-replay comparison, no `hg-*` dependency | yes, same |
| `hugegraph` | 1.8 | umbrella re-exports plus the `hugegraph` binary | blocked, see below |

The internal crates (`hg-common`, `hg-struct`, `hg-transport`, `hg-client`,
`hg-loader`, `hg-backup`, `hg-tools`) are `publish = false` and stay in the
workspace.

## Why the umbrella is blocked

Cargo refuses to publish a package whose dependencies are absent from the
registry, and `hugegraph` depends on the internal crates. There are three ways
out, and the choice belongs to the reviewer because each changes the public
surface:

| Option | Effect | Cost |
|--------|--------|------|
| Publish the `hg-*` crates as well | users can depend on the client alone | six more packages to name, document and keep stable; contradicts the current "internal" decision |
| Fold the modules into `hugegraph` | one crate, no path dependencies | loses the layering that `cargo xtask check-deps` enforces and that `architecture.md` describes |
| Keep the umbrella workspace-only | nothing to publish | users take `hugegraph` from git or a path until the decision is made |

Until that is settled the repository takes the third option: the two neutral
libraries are ready, and the umbrella is built from source.

## Publish order

```bash
cargo publish --dry-run -p gremlin
cargo publish --dry-run -p difft
cargo publish -p gremlin
cargo publish -p difft
```

`gremlin` goes first: `difft` does not depend on it today, but publishing in
dependency order keeps the rule simple for anything added later. The umbrella
joins the list only after one of the options above is chosen.

## Version policy

- The workspace version is `1.8`, matching the HugeGraph line the port tracks;
  the neutral libraries carry their own `0.1`.
- Dependencies inside the workspace are written `x.y`, not `x.y.z`, so patch
  releases do not churn every `Cargo.toml`.
- The registry token has publish and yank rights but not delete, which is
  deliberate: a bad release is yanked and superseded, never removed.

## Before publishing

1. `cargo fmt --all --check`, `cargo clippy --workspace --all-targets
   --all-features -- -D warnings`, `cargo test --workspace --all-features`.
2. `tools/live-check/run.sh` against 1.7.0 with authentication on; CI covers the
   unauthenticated half of it on every push.
3. Refresh `performance.md` if either loader changed: `tools/bench-loader/run.sh`.
4. Check the status page against reality; every claim there is meant to be
   reproducible with the two scripts above.
