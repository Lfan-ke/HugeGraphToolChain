---
title: "Architecture"
linkTitle: "Architecture"
weight: 5
---

## Crates

The repository root is the Cargo workspace (`resolver = "3"`, `edition = "2024"`, `rust-version = "1.100"`).

| Crate | Responsibility |
| :---: | :---: |
| `hugegraph` | Umbrella facade (`client`, `blocking`, `loader`, `backup`, `tools`, `macros`, `cli`) and `hugegraph` binary |
| `gremlin` | Standalone GraphSON v2/v3/untyped codec and TinkerPop 3.8 typestate traversal DSL |
| `difft` | Standalone differential JSON fixture, raw wire-byte assertions, and parity matrix renderer |
| `hugegraph-common` | Runtime-agnostic errors, retry, clock, secrets, atomic FS, compression, and `.properties` |
| `hugegraph-model` | Domain DTOs, schema algebra, Groovy schema parser, traversers, auth, spaces, and tasks |
| `hugegraph-macros` | Optional `#[derive(GraphVertex)]` and `#[derive(GraphEdge)]` procedural macros |
| `hugegraph-transport` | Async `rustls` HTTP transport, route profiles, single-flight JWT refresh, and envelopes |
| `hugegraph-client` | Multi-version async SDK, resource handles, streaming pagination, and `GraphModeGuard` |
| `hugegraph-backup` | Archive store, `blake3`-verified `manifest.json`, legacy Java reader, and dump formatters |
| `hugegraph-loader` | Bounded streaming pipeline, `LineFramer`, binary-bisection poison isolation, and checkpoints |
| `hugegraph-tools` | Graph, schema, task, query, space, backup/restore/migrate/dump, and doctor orchestrators |

## Dependency and Safety Rules

- `unsafe_code = "forbid"` is enforced workspace-wide, and `xtask verify-deps` rejects any `unsafe` outside `crates/verify/`.
- `hugegraph-common` and `hugegraph-model` have zero `tokio` dependencies.
- `gremlin`, `difft`, and `hugegraph-macros` have zero `hugegraph-*` dependencies.
- `hugegraph-transport` depends only on `hugegraph-common` (no `hugegraph-model`).
- `hugegraph-backup` depends only on `hugegraph-common` and `hugegraph-model` (no `hugegraph-client`, `hugegraph-transport`, or `reqwest`).
- `hugegraph-loader` and `hugegraph-tools` do not depend on each other; `hugegraph` (`cli` feature) composes both.

Enforced by `cargo run --manifest-path dev/xtask/Cargo.toml -- verify-deps`.
