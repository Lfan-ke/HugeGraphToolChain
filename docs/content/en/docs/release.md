---
title: "Release"
linkTitle: "Release"
weight: 9
---

## Workspace Crates

The workspace uses `edition = "2024"`, `rust-version = "1.100"`, and `resolver = "3"`. Internal workspace dependencies are specified as two-part `x.y` version constraints so patch releases do not churn manifests.

| Crate | Role | `unsafe` Policy |
| :--- | :--- | :--- |
| `hugegraph` | Facade SDK + single `hugegraph` CLI binary | `forbid` |
| `hugegraph-common` | Errors, secrets, retry, atomic fs, compression (`gzip`/`zstd`) | `forbid` |
| `hugegraph-model` | Schema, graph DTOs, Groovy schema AST parser | `forbid` |
| `hugegraph-transport` | HTTP client, `RouteProfile`, auth, TLS + custom CA | `forbid` |
| `gremlin` | TinkerPop 3.8 typestate DSL + GraphSON codecs | `forbid` |
| `hugegraph-client` | Async REST client handles | `forbid` |
| `hugegraph-backup` | Local + `object_store` backup/restore + Java zip interop | `forbid` |
| `hugegraph-loader` | Streaming loader + optional connectors + `rhai` | `forbid` |
| `hugegraph-tools` | Operational workflows + output formatters | `forbid` |
| `hugegraph-macros` | `#[derive(GraphVertex, GraphEdge)]` | `forbid` |
| `difft` | Differential wire & JSON assertion harness | `forbid` |
| `hugegraph-ffi` | C-ABI / JNI bridge for Java differential tests | Isolated + Miri + Kani |

## Release Verification Checklist

1. `cargo fmt --all -- --config-path config/rustfmt.toml --check`
2. `cargo run --manifest-path dev/xtask/Cargo.toml -- verify-deps`
3. `cargo run --manifest-path dev/xtask/Cargo.toml -- parity-matrix`
4. `cargo run --manifest-path dev/xtask/Cargo.toml -- doc-check`
5. `cargo run --manifest-path dev/xtask/Cargo.toml -- release-check`
6. `cargo clippy --workspace --all-targets --all-features -- -D warnings`
7. `cargo test --workspace --all-features`
8. `bash dev/release/verify_rc.sh --local`
9. Container image build check: `docker build -f deploy/Dockerfile -t hugegraph-toolchain:local .`
